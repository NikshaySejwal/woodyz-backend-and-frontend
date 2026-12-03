# WOODYZ Production Release Checklist

1. **Secrets & Environment:**
   - Set `APP_JWT_SECRET`, `SUPPORT_ENCRYPTION_KEY`, `POSTGRES_PASSWORD`, `APP_DB_PASSWORD`, `SENDGRID_API_KEY`, and `STRIPE_*` in host environment (never commit `.env`).
   - Confirm `APP_RLS_ENABLED=true`, `APP_RATE_LIMIT_ENABLED=true`, `APP_REQUIRE_HTTPS=true`.
   - Set `SPRING_REDIS_HOST` to the Render Redis private hostname and `SPRING_REDIS_PORT` to its port; never use `localhost` for a separate Render service. Keep `APP_RATE_LIMIT_ENABLED=true`. Configure the Render health check to use `/actuator/health/readiness` and confirm it reports `UP` after deployment.
   - Set `APP_CORS_ALLOWED_ORIGINS` / `FRONTEND_ORIGIN` and `APP_CORS_ALLOW_HTTP_LOCALHOST=false`.
   - For Render, confirm the Docker service port matches Spring Boot's `PORT` value (default `10000`); Docker Compose can continue using `SERVER_PORT=8080`.
   - Configure GitHub Actions secrets `PRODUCTION_DATABASE_URL` and `BACKUP_ENCRYPTION_PASSPHRASE` for the encrypted daily backup artifact. Artifacts are retained for at most 90 days; keep Render's managed backups enabled for longer-term recovery.
2. **Pre-Deploy Verification:**
   - Back up the production database, then apply any pending SQL migrations under `backend/db/postgres/migrations` before deploying when schema auto-update is disabled.
   - Backend tests pass (`./mvnw test` / `mvn test`).
   - Frontend production build passes (`npm run build`).
   - Confirm a recent encrypted backup artifact exists and that its passphrase is stored outside GitHub Actions. The workflow validates the dump before upload.
3. **Post-Deploy Smoke Test:**
   - `/actuator/health` returns `UP`.
   - Auth login, signup, password reset, product catalog, and checkout smoke checks pass.
   - If any regression occurs, follow `deployment/rollback.md`.
