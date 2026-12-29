# Project Decisions (`woodyz.in`)

Concise, living record of active decisions. Superseded earlier Oracle-only notes remain in [deployment/oracle-decisions.md](deployment/oracle-decisions.md).

## Locked Architecture (2026-12-29)
- **No hybrid backend — maximum Rust efficiency & minimal lifetime cost:**
  - **Frontend:** `woodyz-frontend/` (**Next.js `16.4.6`**) hosted on **AWS Amplify Gen 3** (free Basic plan, `ap-south-1`, managed HTTPS + WAF).
  - **Backend (`backend-rust/`):** **100% Rust** (`axum`, `tokio`, `lambda_http`, `sqlx`) compiled via `cargo-lambda` for **AWS Lambda (`arm64` Graviton2, `provided.al2023`)** in `ap-south-1` (Always Free: 1M req/mo + 400,000 GB-s/mo).
  - **Database:** **Amazon Aurora DSQL** (single-Region cluster in `ap-south-1`, Always Free: 100,000 DPUs/mo + 1 GB storage, instant scale-to-zero, `$0` idle, no VPC required, IAM token auth).
    - **Tradeoff accepted:** Aurora DSQL does **not** support Row-Level Security (RLS), triggers, stored procedures, or PG extensions (`pg_trgm`, etc.) — all authz/RBAC/ownership checks and audit logging are enforced in Rust middleware + typed repository queries with mandatory negative tests.
    - Optimistic Concurrency Control (`SQLSTATE 40001`) handled via bounded retry helper in Rust.
  - **HTTP Front Door:** **CloudFront** (global, Always Free 1 TB egress + 10M req/mo, ACM cert in `us-east-1`, custom domain `api.woodyz.in`) → Lambda Function URL (protected by origin-verify secret header + JWT/RBAC in Rust), **or** API Gateway HTTP API if CloudFront origin-verify setup isn't preferred (lock in Phase 4).
  - **File uploads:** **Amazon S3** in `ap-south-1` (presigned upload URLs from Rust; ≤ 5 MB, strict content-type allowlist).
  - **Rate limiting (no Redis):** `rate_limits` table in Aurora DSQL (with daily TTL cleanup), keeping one database and `$0` cache cost. Revisit DynamoDB Always Free only if rate-limit DPUs ever become significant.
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
  - **Fresh database (no migration):** Start with a fresh empty Aurora DSQL cluster at launch — legacy H2/Postgres data contained dummy data only and will **not** be migrated.
  - **Admin account:** Provision initial admin via CLI/bootstrap endpoint/script (no hardcoded passwords in repo).
  - **Demo products:** Opt-in seed script (`seed.sql`) for initial testing; keep production clean or intentionally seeded.
  - **Transactional email:** **SendGrid** enabled at launch (add SendGrid DKIM CNAMEs in GoDaddy because `_dmarc` is `p=quarantine`).
  - **Stripe / commerce:** **Disabled** at launch (`APP_COMMERCE_ENABLED=false`, `NEXT_PUBLIC_COMMERCE_ENABLED=false`, `NEXT_PUBLIC_DEMO_PAYMENTS=false`).
  - **Demo payments (`DemoPaymentController`):** Never enabled in production.
- **Oracle Cloud fallback:** Background `ap-mumbai-1` capacity checker (`~/.oci/retry-woodyz-a1.sh`, PID `66744`) kept running in parallel for now.
- **Git workflow:** Commit, push, and merge small incremental changes (avoid large monolithic commits). Every commit/PR description must be precise and include explicit **TODOs** for pending follow-ups.
- **Secrets rule:** Never commit `.env*`, `.secrets/`, keys, or credentials to git.
