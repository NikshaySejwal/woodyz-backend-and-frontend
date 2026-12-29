# Oracle Cloud Always Free Launch Runbook (`woodyz.in`)

Single-VM deployment running PostgreSQL 15, Redis 7, Spring Boot backend, Next.js frontend, uploads, and Caddy (automatic Let's Encrypt HTTPS).

## 1. Create the Oracle Cloud Always Free VM

1. Open **Compute → Instances → Create instance**.
2. **Name:** `woodyz-prod`.
3. **Image:** Ubuntu `24.04` Minimal (or `22.04` Minimal).
4. **Shape:**
   - Recommended: **Ampere (`VM.Standard.A1.Flex`, ARM64)**, `2`–`4` OCPUs, `12`–`24` GB RAM (Always Free quota).
   - If A1 is out of capacity in your region, try another Availability Domain or retry later; the 1 GB AMD Micro shape is too small to build Maven/Next.js images comfortably without tuning heap limits and prebuilding elsewhere.
5. **Networking:** Create/select a VCN with a public subnet and enable **Assign a public IPv4 address**.
6. **SSH keys:** Download the private key (or paste your existing public key) and keep the private key secure locally (`chmod 600 <key>`).
7. **Boot volume:** `50`–`100` GB (Always Free total block storage limit is 200 GB).
8. After creation, reserve the public IPv4 address as a **Reserved Public IP** in Networking so it never changes across restarts.

## 2. Open Ports 80 and 443 in Oracle VCN

In **Networking → Virtual Cloud Networks → `<your-vcn>` → Security Lists → Default Security List → Add Ingress Rules**:

| Source CIDR | Protocol | Destination Port | Purpose |
| --- | --- | --- | --- |
| `0.0.0.0/0` | TCP | `80` | HTTP + Let's Encrypt validation |
| `0.0.0.0/0` | TCP | `443` | HTTPS (`woodyz.in`, `www`, `api`) |

Keep `22` (SSH) restricted to your IP if convenient. Do **not** open `5432`, `6379`, `8080`, or `3000`.

## 3. Point GoDaddy DNS Records to the VM Public IP

In GoDaddy **DNS Management** for `woodyz.in`, leave existing `MX`, `TXT`, and SendGrid verification records intact, and set:

| Type | Name | Value | TTL |
| --- | --- | --- | --- |
| `A` | `@` | `<VM_PUBLIC_IP>` | `600` (or default) |
| `A` | `api` | `<VM_PUBLIC_IP>` | `600` (or default) |
| `CNAME` | `www` | `woodyz.in` | `600` (or default) |

Verify propagation before starting Caddy:

```bash
dig +short woodyz.in
dig +short www.woodyz.in
dig +short api.woodyz.in
```

## 4. Prepare the Ubuntu VM

SSH in (`ssh -i <path-to-key> ubuntu@<VM_PUBLIC_IP>`):

```bash
# Update packages and install Docker Engine + Compose plugin
sudo apt-get update && sudo apt-get upgrade -y
sudo apt-get install -y ca-certificates curl gnupg git ufw postgresql-client

sudo install -m 0755 -d /etc/apt/keyrings
curl -fsSL https://download.docker.com/linux/ubuntu/gpg | sudo gpg --dearmor -o /etc/apt/keyrings/docker.gpg
sudo chmod a+r /etc/apt/keyrings/docker.gpg
echo "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/docker.gpg] https://download.docker.com/linux/ubuntu $(. /etc/os-release && echo "$VERSION_CODENAME") stable" | sudo tee /etc/apt/sources.list.d/docker.list >/dev/null
sudo apt-get update
sudo apt-get install -y docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin
sudo usermod -aG docker "$USER"
newgrp docker

# Add 2 GB swap as safety headroom during builds
sudo fallocate -l 2G /swapfile
sudo chmod 600 /swapfile
sudo mkswap /swapfile
sudo swapon /swapfile
echo '/swapfile none swap sw 0 0' | sudo tee -a /etc/fstab

# Open ports 80 and 443 in the VM OS firewall (Oracle Ubuntu images ship blocking them)
sudo iptables -I INPUT 6 -m state --state NEW -p tcp --dport 80 -j ACCEPT
sudo iptables -I INPUT 6 -m state --state NEW -p tcp --dport 443 -j ACCEPT
sudo apt-get install -y iptables-persistent
sudo netfilter-save
```

> If `iptables -L INPUT --line-numbers` shows a `REJECT` rule before line 6, insert the `ACCEPT` rules directly above that `REJECT` line and run `sudo netfilter-save`.

## 5. Clone Repo, Configure `.env`, and Launch

```bash
git clone <your-repo-url> ~/woodyz
cd ~/woodyz
cp deployment/oracle.env.example .env
chmod 600 .env
nano .env
```

Fill in every `<replace-me-...>` value in `.env` (`openssl rand -hex 48` for secrets). Then build and start:

```bash
docker compose --env-file .env -f docker-compose.yml -f docker-compose.oracle.yml up -d --build
docker compose --env-file .env -f docker-compose.yml -f docker-compose.oracle.yml ps
```

Check logs if anything is still starting (first Maven + Next.js build takes several minutes):

```bash
docker compose --env-file .env -f docker-compose.yml -f docker-compose.oracle.yml logs -f backend caddy
```

## 6. Post-First-Boot Database Hardening (Run Once)

Hibernate (`ddl-auto=update`) creates tables on first boot, then `PostgresRlsInitializer` enables RLS. Apply the stock non-negative check constraint and lookup indexes once after `woodyz-backend` reports healthy:

```bash
docker exec -i woodyz-db psql -U postgres -d woodyz -v ON_ERROR_STOP=1 < backend/db/postgres/migrations/V2026_12_26__product_stock_constraint.sql
docker exec -i woodyz-db psql -U postgres -d woodyz -v ON_ERROR_STOP=1 < backend/db/postgres/migrations/V2026_12_26_2__query_indexes.sql
```

## 7. Verify Live Site

```bash
curl -fsS https://api.woodyz.in/actuator/health
curl -I https://woodyz.in
curl -I https://www.woodyz.in
curl -fsS https://api.woodyz.in/api/products
```

Also verify in a browser:
- `https://www.woodyz.in` redirects permanently to `https://woodyz.in`.
- Sample products appear on `/` and `/products` (SSR works cleanly).
- Admin login works with `ADMIN_USERNAME` / `ADMIN_PASSWORD`.
- Forgot-password triggers a SendGrid email (verify your sender domain/address in SendGrid first).

After confirming first boot, set `APP_SEED_DEMO_DATA=false` in `.env`, then recreate the backend container (and remove `ADMIN_PASSWORD` if desired once your admin user exists):

```bash
docker compose --env-file .env -f docker-compose.yml -f docker-compose.oracle.yml up -d backend
```

## 8. Daily Local Encrypted Backups

Because PostgreSQL stays private on `127.0.0.1:5432`, GitHub Actions in `.github/workflows/backup.yml` cannot connect to it. Create a local daily backup job on the VM:

```bash
mkdir -p ~/woodyz-backups && chmod 700 ~/woodyz-backups
```

Add a daily cron entry (`crontab -e`), replacing `<passphrase-file>` with a root/user-readable `chmod 600` file containing a strong backup passphrase (also saved in your password manager):

```cron
0 2 * * * bash -lc 'umask 077; ts=$(date -u +\%Y\%m\%dT\%H\%M\%SZ); docker exec woodyz-db pg_dump -U postgres -d woodyz --format=custom --no-owner --no-acl | gpg --batch --yes --pinentry-mode loopback --passphrase-file /home/ubuntu/.backup-passphrase --symmetric --cipher-algo AES256 --output /home/ubuntu/woodyz-backups/woodyz-${ts}.dump.gpg && find /home/ubuntu/woodyz-backups -name "*.dump.gpg" -mtime +14 -delete'
```

Also back up `~/woodyz/data/uploads` periodically, and copy encrypted dumps off-server (e.g. Oracle Object Storage Always Free bucket or your local machine).

## 9. Updates & Rollback

```bash
cd ~/woodyz
git pull
docker compose --env-file .env -f docker-compose.yml -f docker-compose.oracle.yml up -d --build
```

To roll back, check out the previous git commit (or restore image tags per `deployment/rollback.md`) and re-run `up -d --build`.
