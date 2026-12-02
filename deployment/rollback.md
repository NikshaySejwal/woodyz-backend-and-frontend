# WOODYZ Rollback Procedure

## 1. Application Image Rollback (Fast Path)
`docker-compose.yml` parameterizes both runtime images via `BACKEND_IMAGE` and `FRONTEND_IMAGE`:

1. Set the previous known-good image tags in `.env` or shell environment:
   ```bash
   export BACKEND_IMAGE=woodyz-backend:<previous-tag>
   export FRONTEND_IMAGE=woodyz-frontend:<previous-tag>
   ```
2. Redeploy without rebuilding:
   ```bash
   docker compose up -d --no-build
   ```
3. Verify health and storefront readiness:
   - `GET /actuator/health` returns `{"status":"UP"}`
   - Storefront `/` and `/products` return HTTP `200`

## 2. Database Migration & Restore Guidance
- **Backward-compatible migrations only:** Never drop or rename live columns/tables in the same release that removes application references; deploy additive schema changes first so image rollback remains safe.
- **Point-in-time / dump restore (if data corruption occurred):**
  ```bash
  docker exec -i woodyz-db pg_restore -U postgres -d woodyz --clean --if-exists < backup.dump
  ```
- Re-verify PostgreSQL RLS policies are active (`APP_RLS_ENABLED=true`).
