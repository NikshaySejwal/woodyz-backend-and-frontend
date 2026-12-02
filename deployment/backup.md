# PostgreSQL Backups

The daily GitHub Actions workflow runs `deployment/backup-postgres.sh`. It creates a PostgreSQL custom-format dump, checks that `pg_restore` can read its directory, encrypts it with GnuPG AES-256, and uploads only the encrypted file as a workflow artifact.

## Required GitHub Actions secrets

- `PRODUCTION_DATABASE_URL`: the PostgreSQL connection URL used by `pg_dump`.
- `BACKUP_ENCRYPTION_PASSPHRASE`: a strong passphrase stored separately in the approved password manager. Do not store it in the repository or alongside downloaded backups.

Run the workflow manually after configuring these secrets. A successful run must contain an artifact named `woodyz-postgres-<run id>` with one non-empty `.dump.gpg` file. GitHub artifact storage is temporary (up to 90 days); it is not the long-term backup. Keep the database host's managed backups enabled as well.

## Recovery verification

Download the artifact and decrypt it on a trusted machine into a disposable, empty PostgreSQL database. Use the passphrase from the password manager when GnuPG prompts, then restore with `pg_restore`. Confirm expected tables and a small set of known records before considering the artifact usable. Never test a restore against production or overwrite an existing database.

Keep the passphrase separate from the artifact. Anyone with both can read the database contents, so limit access to the workflow, artifacts, and passphrase.
