# Oracle Cloud Launch Decisions (`woodyz.in`)

- **Hosting:** Single Oracle Cloud Always Free VM runs everything (Next.js frontend, Spring Boot backend, PostgreSQL 15, Redis 7, file uploads, and Caddy HTTPS reverse proxy). No Neon, Upstash, or Render.
- **Tenancy & region (verified):** `<redacted-tenancy>`, home region `India West (Mumbai)` (`ap-mumbai-1`), Free Trial active — provision **Always Free-eligible** resources only. Existing instances/VCNs/reserved IPs: none.
- **Retry strategy:** Every **2 minutes**, `~/.oci/retry-woodyz-a1.sh` (log `~/.oci/retry-woodyz-a1.log`, kept awake via `caffeinate -i -w`) calls OCI `compute-capacity-report create` to check **all 3 `VM.Standard.A1.Flex` sizes simultaneously** (`4c/24g`, `2c/12g`, `1c/6g`, `ap-mumbai-1` `AD-1`) in one API call without hitting `LaunchInstance` `429` limits. As soon as any size reports `AVAILABLE`, it immediately launches the **largest available** (`ubuntu-24.04-minimal` `aarch64`, `50` GB boot), logs exact HTTP status/code/message (or `SUCCESS!`), sends a macOS notification, and exits. Auto-skips `4c/24g` on `LimitExceeded`; `180s` backoff on `HTTP 429`. (Remind: verify Always Free post-trial A1 cap before trial ends if `4c/24g` wins.)
- **OCI API key:** Dedicated local key at `~/.oci/oci_api_key.pem` (fingerprint stored locally in `~/.oci/config`); revoke in OCI Console anytime after VM creation.
- **Note on A1 quota:** Tenancy currently shows Free Trial limit `16` OCPUs / `96` GB regional (`ap-mumbai-1`), so `2` OCPUs / `12` GB RAM stays safely within Always Free allowance (`3,000` OCPU-hrs / `18,000` GB-hrs per month) even after the trial ends.
- **Networking & DNS state:** `woodyz-vcn` (`10.0.0.0/16`), `woodyz-igw` (no NAT Gateway), `woodyz-public-subnet` (`10.0.0.0/24`), and Default Security List (`0.0.0.0/0` TCP `22`/`80`/`443` + `10.0.0.0/24` TCP `8080`) are created and ready. GoDaddy DNS (`woodyz.in`) is untouched (all 17 original records preserved). Review screen (`woodyz-web`, `E2.1.Micro`) left open in Tab 21.
- **SSH key:** Local ed25519 key at `~/.ssh/woodyz_oracle_ed25519` (only public key pasted into Oracle Cloud).
- **Deployment workflow:** Maintain production config files and a runbook in this repo; user runs commands on the VM with server-side secrets.
- **Domain & routing (GoDaddy DNS, verified):** Subdomains — `woodyz.in` (frontend), `www.woodyz.in` (existing `CNAME` → `woodyz.in.`, redirects to `https://woodyz.in`), `api.woodyz.in` (backend, new `A` record).
  - Currently `A` `@` is `Parked`; no `api` record exists yet.
  - **Preserve Microsoft 365 email records** (`MX`, `autodiscover`, `email`, `lyncdiscover`, `msoid`, `sip`, `TXT` verification, `SPF`, `_dmarc` `p=quarantine`, both `SRV` records).
  - **SendGrid DNS:** None present yet — must add SendGrid domain authentication (DKIM CNAMEs) because `_dmarc` is `p=quarantine`.
- **Secrets handling:** Stored only in `.env` on the VM (never committed to git or pasted in chat).
- **Integrations & initial data:**
  - **Admin account:** Enabled on first boot via `ADMIN_USERNAME`, `ADMIN_PASSWORD`, `ADMIN_EMAIL`.
  - **Sample demo products:** Seed on first boot (`APP_SEED_DEMO_DATA=true`), then set back to `false` once initialized.
  - **SendGrid email:** Enabled at launch (`SENDGRID_API_KEY`).
  - **Stripe / commerce:** Disabled at launch (`APP_COMMERCE_ENABLED=false`, `NEXT_PUBLIC_COMMERCE_ENABLED=false`, `NEXT_PUBLIC_DEMO_PAYMENTS=false`).
