# Project Decisions (`woodyz.in`)

Concise, living record of active decisions. Superseded earlier Oracle-only notes remain in [deployment/oracle-decisions.md](deployment/oracle-decisions.md).

## Locked Architecture (2026-12-29)
- **No hybrid backend — maximum Rust efficiency & minimal lifetime cost:**
  - **Frontend:** `woodyz-frontend/` (**Next.js `16.4.6`**) hosted on **AWS Amplify Gen 3** (free Basic plan, `ap-south-1`, managed HTTPS + WAF).
  - **Backend (`backend-rust/`):** **100% Rust** (`axum`, `tokio`, `lambda_http`, `sqlx`) compiled via `cargo-lambda` for **AWS Lambda (`arm64` Graviton2, `provided.al2023`)** in `ap-south-1` (Always Free: 1M req/mo + 400,000 GB-s/mo).
  - **Database (UPDATED 2026-12-30 — Option 3 + pluggable DAO):** **Amazon DynamoDB Always Free** single-table design (`woodyz-<env>`, `PK`/`SK` + overloaded `GSI1` `GSI1PK`/`GSI1SK` + TTL `ttl_epoch`) in `ap-south-1`, behind a runtime-switchable **DAO layer** (`DB_BACKEND=dynamodb|postgres`, default `dynamodb`).
    - **Provisioned capacity pinned to Always Free forever:** Total **`25 RCU / 25 WCU`** across both environments (`production`: `15/15` base + `3/3` `GSI1` = `18/18`; `preview`: `5/5` base + `2/2` `GSI1` = `7/7`) + `25 GB` storage (`$0.00/mo` lifetime, zero VPC, zero NAT Gateway, native IAM auth).
    - **Switchable anytime:** Changing `DB_BACKEND=postgres` + setting `DATABASE_URL` or `DSQL_CLUSTER_ENDPOINT` switches back to PostgreSQL / Aurora DSQL / Neon / Supabase with **zero code changes**.
    - **Supersedes Aurora DSQL** after AWS returned `ValidationException: Aurora DSQL can't create the cluster. Contact AWS Support for more details.` (Request ID `9684a0ac-1b52-45b2-9909-630d1ccce9cd`). Aurora PostgreSQL Serverless v2 was rejected because storage is not lifetime Always Free after credits expire (`2027-06-29`). All 15 partial preview resources were destroyed on `2026-12-30`.
  - **HTTP Front Door (UPDATED 2026-12-30):** Lambda Function URL directly (`cloudfront_enabled = false` default) for preview because new AWS project returned `AccessDenied: Your account must be verified before you can add new CloudFront resources`. Once AWS Support verifies CloudFront for custom domain `api.woodyz.in`, flip `cloudfront_enabled = true` to re-enable **CloudFront** (`X-Origin-Verify` header enforcement automatically turns back on; zero code changes). All API routes remain protected by JWT HS512, RBAC, strict CORS allowlist, security headers, and DynamoDB rate limiting.
  - **File uploads:** **Amazon S3** in `ap-south-1` (presigned upload URLs from Rust; ≤ 5 MB, strict content-type allowlist).
  - **Rate limiting (no Redis):** TTL fixed-window items (`RATE#<hash>#<bucket>`, `ttl_epoch`) in DynamoDB Always Free (or `rate_limits` table when `DB_BACKEND=postgres`), keeping one database and `$0` cache cost.
  - **Scheduled job:** **EventBridge Scheduler** (`0 0 2 * * *`, `ap-south-1`) invoking Rust Lambda cleanup (replaces `AdminAuditService.java:49` `@Scheduled`).
  - **Secrets:** **AWS SSM Parameter Store** (`SecureString`, Standard tier — Always Free) in `ap-south-1`, cached in warm Lambda memory.
- **Launch scope:** **Full parity before first launch** — port all **23 entities**, **24 controllers**, and **20 services** (including ERP inventory, stock ledger, parties, POs, GST billing, expenses, manufacturing catalog/content/quotes/estimates/jobs/invoices) before deploying production.
  - Keep Java `backend/` **read-only as reference** until parity + Pact + negative authz tests pass; remove only at post-cutover cleanup with user confirmation.

## Environment, Domain & Integrations
- **AWS project:** Configured locally under CLI profile **`woodyz-aws`**, selected Region **`ap-south-1`** (Mumbai) *(project ID omitted from public repo)*.
  - Plan: **`FREE`** (`ACTIVE`, `$100.00` USD credits remaining, expires `2027-06-29` — hard protection, zero surprise charges).
  - Verified accessible via CLI in `ap-south-1`: `amplifygen3`, `dsql`, `lambda`, `s3`.
  - Keep all Regional resources strictly in **`ap-south-1`** (no Lambda@Edge, no StackSets, no cross-Region replication/routing). CloudFront + its ACM cert are allowed in `us-east-1`.
- **Guidance level (`AGENTS.md`):** **`MEDIUM`** (ask up to 2 clarifying questions per task when something is ambiguous or risky).
- **Domain & DNS (GoDaddy):** `woodyz.in` (default GoDaddy nameservers). Use **manual DNS records** (`--dns-type manual` on Amplify Gen 3) — **never** delegate nameservers. Preserve all 15 existing Microsoft 365 email records (`MX`, `TXT` verification, `SPF`, `_dmarc` `p=quarantine`, `autodiscover`, `email`, `lyncdiscover`, `msoid`, `sip`, `_domainconnect`, both `SRV`).
- **Launch integrations & data:**
  - **Fresh database (no migration):** Start with a fresh empty DynamoDB table (`woodyz-<env>-data`) at launch — legacy H2/Postgres data contained dummy data only and will **not** be migrated.
  - **Admin account:** Provision initial admin via CLI/bootstrap endpoint/script (no hardcoded passwords in repo).
  - **Demo products:** Opt-in seed script (`seed.sql`) for initial testing; keep production clean or intentionally seeded.
  - **Transactional email:** **Deferred to future scope (2026-12-30)** — SendGrid API key (`SENDGRID_API_KEY`) and GoDaddy DKIM CNAMEs will be configured later; preview deploys without SendGrid.
  - **CloudFront verification (backlog / future scope, 2026-12-30):** Needed for custom API domain `api.woodyz.in`. Project returned `AccessDenied: Your account must be verified before you can add new CloudFront resources`. Once AWS Support verifies CloudFront, flip `cloudfront_enabled = true` to place CloudFront + `X-Origin-Verify` back in front of the Lambda Function URL. Until then, the Function URL accepts direct HTTPS traffic guarded by JWT HS512, RBAC, strict CORS, security headers, and DynamoDB rate limiting.
  - **GST issuer configuration:** **Deferred to future scope (2026-12-30)** — `APP_COMPANY_GST_STATE_CODE`, `APP_COMPANY_GSTIN`, and `APP_COMPANY_BILLING_ADDRESS` will be added later; billing preview/draft/issue routes safely return `503` until set.
  - **Stripe / commerce:** **Disabled** at launch (`APP_COMMERCE_ENABLED=false`, `NEXT_PUBLIC_COMMERCE_ENABLED=false`, `NEXT_PUBLIC_DEMO_PAYMENTS=false`).
  - **Infrastructure as Code & Deployments:** Use **Terraform** (`infra/`) for AWS resources and deploy **only via GitHub Actions** (OIDC `AWS_DEPLOY_ROLE_ARN`, no manual local deploys or long-lived AWS keys). Amplify Gen 3 web hosting is configured via `woodyz-frontend/amplify.jsonc`.
  - **Aurora DSQL blocker (2026-12-30):** Both Terraform and CLI `aws dsql create-cluster` in `ap-south-1` returned `ValidationException: Aurora DSQL can't create the cluster. Contact AWS Support for more details.` (Request ID `9684a0ac-1b52-45b2-9909-630d1ccce9cd`), despite quota `20.0` and DSQL being listed as Free Tier supported. All 15 partially created preview resources were immediately destroyed via `terraform destroy`.
  - **Database cost constraint (RESOLVED 2026-12-30):** User required a **truly lifetime-free** database (not Aurora PostgreSQL Serverless v2, whose storage is billed after Free Plan credits expire on `2027-06-29`). Resolved by switching default to **DynamoDB Always Free** (`25 GB + 25 RCU/WCU` provisioned + `ttl_epoch`) behind a runtime-switchable `Dao` layer (`DB_BACKEND=dynamodb|postgres`).
  - **Code cleanup gate:** Show live demo first; do **not** delete Java `backend/` or Oracle fallback configs until after the demo and explicit user confirmation.
  - **Demo payments (`DemoPaymentController`):** Never enabled in production.
- **Oracle Cloud fallback:** Background `ap-mumbai-1` capacity checker (`~/.oci/retry-woodyz-a1.sh`, PID `66744`) kept running in parallel for now.
- **Git workflow:** Commit, push, and merge small incremental changes (avoid large monolithic commits). Every commit/PR description must be precise and include explicit **TODOs** for pending follow-ups.
- **Secrets rule:** Never commit `.env*`, `.secrets/`, keys, or credentials to git.
