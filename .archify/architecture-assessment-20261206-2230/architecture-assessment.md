# WOODYZ Architecture Assessment

## Scope and provenance

- Repository: `NikshaySejwal/backend`
- Credential-free origin: `https://github.com/NikshaySejwal/backend.git`
- Pinned revision: `edcb9211e0e5aa4b82df58cec3d29e9cf1369502`
- Assessment date: 2026-12-06
- Worktree: dirty (`49` changed/untracked paths reported at analysis time)
- Verification status: implementation facts below are traced to source. Runtime topology, external capacity, production provider settings, and production infrastructure were not executed or assumed.

## Executive summary

WOODYZ is a monolithic Spring Boot REST backend behind a Next.js Pages Router storefront and admin UI. PostgreSQL is the authoritative relational store, Redis is used for distributed API and authentication rate counters, Stripe is used for payment intents and webhooks, and SendGrid is used for transactional email. The Docker Compose topology has one frontend container, one backend container, PostgreSQL, Redis, and a host-mounted upload directory.

No asynchronous job subsystem or durable queue is present in the inspected implementation. Payment, email, and database operations are synchronous from the application request path. Uploads are filesystem-backed rather than object-storage-backed.

## Prioritized findings

### Critical

1. **Redis is a fail-closed availability dependency for every `/api/**` request.**
   - The rate limiter returns HTTP `503` when Redis is unavailable or returns no counter ([RateLimitFilter.java](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/java/com/example/woodyzbackend/security/RateLimitFilter.java:43), [RateLimitFilter.java](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/java/com/example/woodyzbackend/security/RateLimitFilter.java:50)).
   - The Redis-backed filter applies to all `/api/**` traffic, while its generic bucket is 120 requests per 60 seconds ([RateLimitFilter.java](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/java/com/example/woodyzbackend/security/RateLimitFilter.java:73), [RateLimitFilter.java](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/java/com/example/woodyzbackend/security/RateLimitFilter.java:92)).
   - Impact: Redis outage blocks login and API operations across the application rather than only degrading rate-limit protection.
   - Assumption: production Redis service availability is unknown; this finding does not claim an outage has occurred.

### High

2. **JWTs are stored in browser `localStorage`, with no refresh or server-side revocation flow.**
   - Login stores the token in `localStorage` and Axios attaches it to later requests ([AuthContext.js](/C:/Users/lucky/Desktop/WOODYZ/woodyz-frontend/context/AuthContext.js:21), [api.js](/C:/Users/lucky/Desktop/WOODYZ/woodyz-frontend/lib/api.js:19)).
   - Backend expiration is one hour and JWT signatures use HS512 ([application.properties](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/resources/application.properties:17), [JwtTokenProvider.java](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/java/com/example/woodyzbackend/security/JwtTokenProvider.java:21)).
   - Logout only removes the local token ([AuthContext.js](/C:/Users/lucky/Desktop/WOODYZ/woodyz-frontend/context/AuthContext.js:67)).
   - Impact: stolen or retained bearer tokens remain usable until expiry; localStorage increases XSS consequence. The repository contains CSP headers, but CSP does not eliminate all script/XSS risk.

3. **PostgreSQL RLS has context-failure behavior that can be silent.**
   - RLS context values are set through `set_config`, but failures are caught and logged while request processing continues ([PostgresRlsContext.java](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/java/com/example/woodyzbackend/security/PostgresRlsContext.java:128)).
   - RLS startup requires a non-bypassable application role and enables/forces RLS on 23 listed tables ([PostgresRlsInitializer.java](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/java/com/example/woodyzbackend/config/PostgresRlsInitializer.java:18), [PostgresRlsInitializer.java](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/java/com/example/woodyzbackend/config/PostgresRlsInitializer.java:41)).
   - Impact: database-policy guarantees depend on context setup succeeding; continued chain execution after a context setup failure deserves explicit fail-fast verification.

4. **The backend has two database configurations with materially different deployment behavior.**
   - Default properties select H2 in-memory, H2 when no Spring datasource driver override is supplied, and DDL auto-update ([application.properties](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/resources/application.properties:1)).
   - Docker Compose overrides the datasource to PostgreSQL and enables RLS/rate limiting ([docker-compose.yml](/C:/Users/lucky/Desktop/WOODYZ/docker-compose.yml:33), [docker-compose.yml](/C:/Users/lucky/Desktop/WOODYZ/docker-compose.yml:48)).
   - Impact: local, test, or misconfigured deployment behavior may diverge from production. H2 is not evidence of PostgreSQL-only behavior, and RLS is disabled by default.

5. **Monolithic deployment has no explicit service scaling or load-balancing topology.**
   - Docker Compose runs one named backend and frontend container ([docker-compose.yml](/C:/Users/lucky/Desktop/WOODYZ/docker-compose.yml:32), [docker-compose.yml](/C:/Users/lucky/Desktop/WOODYZ/docker-compose.yml:76)).
   - Application state is mixed across PostgreSQL, Redis, filesystem uploads, and external providers.
   - Impact: frontend/backend/container replication cannot scale independent roles, and host upload storage is not shared durable storage across replicas.

### Medium

6. **Upload storage is host-volume-backed and local to the deployed node.**
   - Docker mounts `./data/uploads` into `/app/data/uploads` ([docker-compose.yml](/C:/Users/lucky/Desktop/WOODYZ/docker-compose.yml:67)).
   - The application exposes uploads at `/uploads/**` and serves image resources publicly ([SecurityConfig.java](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/java/com/example/woodyzbackend/config/SecurityConfig.java:116)).
   - Impact: container replacement and horizontal replicas can create inconsistent or lost-file behavior unless the host volume is durable and shared.

7. **Email delivery is synchronous and order confirmation failures are not propagated.**
   - Order confirmation catches SendGrid exceptions and logs only ([EmailService.java](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/java/com/example/woodyzbackend/service/EmailService.java:20)).
   - Password reset propagates SendGrid failure in the service and public endpoint responses remain generic ([PasswordResetService.java](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/java/com/example/woodyzbackend/service/PasswordResetService.java:48), [AuthController.java](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/java/com/example/woodyzbackend/controller/AuthController.java:85)).
   - Impact: delivery observability and retry semantics differ between workflows; no durable retry queue is present.

8. **The backend has structural module coupling.**
   - Archify source analysis reports a six-module structural cycle involving `config` and `entity`; the report is static and does not prove runtime initialization failure.
   - Representative hotspots include `OpenApiConfig.accessFor` (complexity 40) and `AdminSearchController.search` (complexity 27).
   - Impact: localized changes in configuration/entity areas have broader dependency review scope.

9. **Several controllers serialize JPA entities directly.**
   - Order, support, coupon, and other routes return entity types or `Iterable` entity collections ([OrderController.java](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/java/com/example/woodyzbackend/controller/OrderController.java:43), [API_ROUTE_INVENTORY.md](/C:/Users/lucky/Desktop/WOODYZ/API_ROUTE_INVENTORY.md:157)).
   - Impact: persistence shape and API contract can drift together. DTO coverage does not eliminate this risk for every endpoint.

### Low

10. **README documentation is primarily framework boilerplate.**
   - Frontend README still describes generic create-next-app startup and a placeholder API route ([README.md](/C:/Users/lucky/Desktop/WOODYZ/woodyz-frontend/README.md:1)).
   - Missing: current architecture decision record, backend/frontend startup topology, environment matrix, production dependency ownership, backup RPO/RTO, and Redis/PostgreSQL failure behavior.

11. **Client-side API base resolution is split across browser and server paths.**
   - Browser and server clients use `NEXT_PUBLIC_API_URL`/`BACKEND_URL` variants ([api.js](/C:/Users/lucky/Desktop/WOODYZ/woodyz-frontend/lib/api.js:1)).
   - Docker sets `BACKEND_URL` for server-side use ([docker-compose.yml](/C:/Users/lucky/Desktop/WOODYZ/docker-compose.yml:81)).
   - Impact: configuration drift is possible between browser, SSR, and Docker environments.

## Verified architecture

### Frontend

- Next.js 16 Pages Router application with React 19.
- Axios client attaches JWT from `localStorage`.
- Auth context fetches `/api/user/profile` after login and stores only client-visible user state.
- Security headers and CSP are configured in `next.config.mjs`.
- Frontend source is containerized and starts with `npm start`.

Evidence: [package.json](/C:/Users/lucky/Desktop/WOODYZ/woodyz-frontend/package.json:1), [api.js](/C:/Users/lucky/Desktop/WOODYZ/woodyz-frontend/lib/api.js:1), [AuthContext.js](/C:/Users/lucky/Desktop/WOODYZ/woodyz-frontend/context/AuthContext.js:21), [next.config.mjs](/C:/Users/lucky/Desktop/WOODYZ/woodyz-frontend/next.config.mjs:1).

### Backend

- Spring Boot monolith using Spring Web, Security, JPA, Redis, validation, Actuator, Stripe, SendGrid, and springdoc dependencies.
- Stateless security session policy.
- Controllers are grouped by authentication, products, orders, payments, reviews, support, manufacturing, inventory, billing, and administration.
- JWT validation loads a Spring `UserDetails` principal.
- Route authorization is expressed in `SecurityConfig`; some controller/service methods also verify ownership or roles.

Evidence: [pom.xml](/C:/Users/lucky/Desktop/WOODYZ/backend/pom.xml:1), [SecurityConfig.java](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/java/com/example/woodyzbackend/config/SecurityConfig.java:40), [JwtAuthenticationFilter.java](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/java/com/example/woodyzbackend/security/JwtAuthenticationFilter.java:26).

### Data and caching

- PostgreSQL via Docker Compose and JPA/Hibernate.
- Redis via Spring `StringRedisTemplate` for rate limiting.
- `@Upstash/Redis` exists in the frontend dependency set, but no frontend source usage was found in the analyzed implementation.
- Upload files are persisted to a host-mounted volume.

Evidence: [docker-compose.yml](/C:/Users/lucky/Desktop/WOODYZ/docker-compose.yml:2), [application.properties](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/resources/application.properties:43), [lib/redis.ts](/C:/Users/lucky/Desktop/WOODYZ/woodyz-frontend/lib/redis.ts:1).

### Authentication and authorization

- Public endpoints include auth, public products/catalog, public reviews, support intake, manufacturing quotes, and payment webhooks.
- Protected APIs require JWT authentication or role matchers.
- Admin role groups include `ADMIN`, `SUPER_ADMIN`, `SALES`, `MANUFACTURING`, `FINANCE`, `INVENTORY`, and `READ_ONLY`.
- CORS explicitly allows configured origins and optional localhost origins; credentials are enabled.
- RLS context is set transaction-locally and role-specific staff flags are mapped to database policies.

Evidence: [SecurityConfig.java](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/java/com/example/woodyzbackend/config/SecurityConfig.java:53), [PostgresRlsContext.java](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/java/com/example/woodyzbackend/security/PostgresRlsContext.java:38), [SecurityConfig.java](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/java/com/example/woodyzbackend/config/SecurityConfig.java:168).

### External integrations

- Stripe creates server-calculated payment intents and verifies signed webhooks.
- SendGrid sends order confirmation and password-reset email.
- No external message queue or workflow engine is present in the source.

Evidence: [PaymentController.java](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/java/com/example/woodyzbackend/controller/PaymentController.java:43), [StripeService.java](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/java/com/example/woodyzbackend/service/StripeService.java:19), [EmailService.java](/C:/Users/lucky/Desktop/WOODYZ/backend/src/main/java/com/example/woodyzbackend/service/EmailService.java:17).

## API flow trace

1. Browser UI calls the Axios client.
2. Axios reads `NEXT_PUBLIC_API_URL` or falls back to localhost in development.
3. Axios attaches `Authorization: Bearer <JWT>` from `localStorage`.
4. Spring `JwtAuthenticationFilter` extracts and validates the JWT.
5. With RLS enabled, `PostgresRlsContext` sets transaction-local PostgreSQL context, loads the user, and installs Spring authorities.
6. `SecurityConfig` route matchers and method authorization decide access.
7. `RateLimitFilter` increments Redis counters before application processing.
8. Controller delegates to service/repository layers.
9. JPA/JDBC reads or writes PostgreSQL.
10. 401 responses clear the frontend token and redirect to login.

## Scalability and single points of failure

### Single points of failure

- Backend process: one application container/process handles REST, RLS, Stripe, email, and filesystem uploads.
- PostgreSQL: source of truth for users, orders, billing, manufacturing, inventory, and support.
- Redis: fail-closed dependency for `/api/**` when enabled.
- Host-mounted upload directory: persistence and cross-replica availability depend on deployment storage.
- Stripe and SendGrid: external availability affects payment and email flows.

### Bottlenecks

- Synchronous external calls on payment/email paths.
- Direct JPA entity response paths and broad service/repository coupling.
- Redis counter operations occur before every API request and for a Redis Lua increment.
- Large admin pages and monolithic controller/service modules increase change and test coupling.
- No application queue, worker, cache aside, or bulkhead is implemented.

## Assumptions and unknowns

- Production hosting, replica count, load balancing, TLS termination, and database sizing were not verified.
- Redis provider and network behavior were not runtime-tested.
- PostgreSQL RLS policies were inspected, but a live policy/execution test was not performed.
- Stripe webhook processing proves event signature and records an event; downstream order-payment reconciliation behavior was not fully traced as an async workflow.
- Upload backup and replication behavior is deployment-dependent.
- Frontend SSR usage of `BACKEND_URL` is present in configuration, but no complete SSR API call inventory proves it is the active browser-independent path across every page.

## Missing documentation

- Backend architecture and module ownership guide.
- Environment-variable matrix with required vs optional values and secret handling.
- Database topology, migration ownership, RLS policy matrix, and disaster recovery runbook validation.
- Redis availability and degradation policy.
- JWT threat model, key rotation, logout/revocation, refresh design, and token lifetime.
- Stripe reconciliation and webhook replay/idempotency design.
- Upload storage durability and backup policy.
- Deployment topology, replica count, autoscaling, health readiness, and rollback validation.
- API contract governance beyond generated OpenAPI/Pact samples.

## Recommended improvements

1. Make Redis fail-open or explicitly degrade service in a documented, tested mode when rate protection cannot be contacted.
2. Fail startup or fail requests fast if RLS context setup fails while RLS is enabled.
3. Replace `localStorage` bearer tokens with a more suitable session strategy or reduce XSS exposure and add explicit refresh/revocation design.
4. Separate local H2/test behavior from production PostgreSQL and make schema migrations explicit.
5. Move uploads to durable object storage and define backup/replication behavior.
6. Add explicit Redis/PostgreSQL/Stripe/SendGrid health and retry tests.
7. Establish one architecture baseline and API/data ownership guide, and keep it generated or reviewed in CI.
8. Add asynchronous/outbox processing for email and payment reconciliation if business reliability requires it.
