# WOODYZ Frontend

Next.js (`16.4.6`, Pages Router) storefront, manufacturing portal, and admin ERP UI for [woodyz.in](https://woodyz.in), hosted on **AWS Amplify Gen 3** (`ap-south-1`).

## Commands

```bash
npm ci
npm run dev
npm run test:manufacturing-quote
npm run build
```

## Notes

- Deployed via GitHub Actions (`.github/workflows/aws-deploy.yml`), never locally.
- Uses `amplify.jsonc` (`@aws-amplifygen3/adapter-nextjs`).
- API base URL comes from `NEXT_PUBLIC_API_URL` / `BACKEND_URL` (pointing to the Rust ARM64 Lambda backend).
- `pages/_app.js` defines `MyApp.getInitialProps` as a temporary workaround for `@aws-amplifygen3/adapter-nextjs` `1.1.1` serving extensionless static Pages Router HTML as `application/octet-stream`.
