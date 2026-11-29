# WOODYZ API Route Inventory

Static inventory from the checked Spring controller annotations and `SecurityConfig`. The generated OpenAPI artifact is in `api/woodyz-openapi.json`. This worksheet remains useful for access rules and behavior that automatic generation cannot infer.

## Routes

| Method | Path | Request | Successful response | Access in current source |
|---|---|---|---|---|
| GET | `/actuator/health` | — | health object | Public |
| POST | `/api/auth/login` | `LoginRequest` JSON | auth response | Public |
| POST | `/api/auth/signup` | `SignUpRequest` JSON | auth response | Public |
| GET | `/api/analytics/summary` | — | `Map<String,Object>` | ADMIN |
| GET | `/api/config` | — | `Map<String,Object>` | ADMIN |
| GET | `/api/coupons` | — | `Iterable<Coupon>` | ADMIN |
| POST | `/api/coupons` | `Coupon` JSON | `Coupon` | ADMIN |
| PUT | `/api/coupons/{id}` | `Coupon` JSON | `Coupon` | ADMIN |
| DELETE | `/api/coupons/{id}` | — | empty | ADMIN |
| POST | `/api/payments/demo-intent` | `DemoPaymentIntentRequest` JSON | `ResponseEntity<?>` | Authenticated; present only under the `local-demo` profile |
| POST | `/api/manufacturing/quotes` | `ManufacturingQuoteRequestCreateDTO` JSON | `ManufacturingQuoteSubmissionResponseDTO` | Public |
| GET | `/api/manufacturing/quotes/admin` | — | list of `ManufacturingQuoteResponseDTO` | ADMIN |
| GET | `/api/orders` | — | `Iterable<Order>` | ADMIN |
| GET | `/api/orders/{id}` | — | `Order` | Authenticated; controller checks order access |
| GET | `/api/orders/user/{userId}` | — | `Iterable<Order>` | Authenticated; service selects current user's orders; path ID is unused by controller |
| GET | `/api/orders/{id}/history` | — | order status history | Authenticated; controller checks order access |
| POST | `/api/orders` | `Order` JSON | `ResponseEntity<?>` | Authenticated |
| PUT | `/api/orders/{id}/status` | optional map with `status` and optional delivery fields | `Order` | Authenticated; service applies access rules |
| POST | `/api/payments/create-payment-intent` | JSON map with `items[{productId,quantity}]`; `Idempotency-Key` UUID header | map including `clientSecret` and amount | Authenticated |
| POST | `/api/payments/webhook` | raw body; `Stripe-Signature` header | `ResponseEntity<?>` | Public webhook route |
| GET | `/api/products` | optional `category` query | `List<Product>` | Public |
| GET | `/api/products/admin` | — | `List<Product>` | ADMIN |
| POST | `/api/products/images` | multipart `file` | `ResponseEntity<?>` | ADMIN |
| GET | `/api/products/{id}` | — | `Product` | Public |
| POST | `/api/products/` | `Product` JSON | `Product` | ADMIN |
| PUT | `/api/products/{id}` | `Product` JSON | `Product` | ADMIN |
| DELETE | `/api/products/{id}` | — | empty | ADMIN |
| GET | `/uploads/{filename}` | — | image resource | Public |
| GET | `/api/reviews/product/{productId}` | — | `List<Review>` | Public |
| GET | `/api/reviews/user` | — | `List<Review>` | Authenticated |
| GET | `/api/reviews/product/{productId}/summary` | — | `ReviewSummaryDTO` | Public |
| POST | `/api/reviews` | `Review` JSON | `Review` | Authenticated |
| GET | `/api/support` | — | `Iterable<SupportTicket>` | ADMIN |
| GET | `/api/support/user` | — | user's tickets | Authenticated |
| GET | `/api/support/{id}` | — | `SupportTicket` | Authenticated; controller checks ticket owner |
| POST | `/api/support` | `SupportTicketCreateRequestDTO` JSON | `SupportTicket` | Public |
| PUT | `/api/support/{id}/status` | JSON string status | `SupportTicket` | ADMIN |
| POST | `/api/support/{id}/message` | optional JSON map with `message` | `SupportTicket` | ADMIN |
| GET | `/api/users/{username}` | — | `UserProfileDTO` | Authenticated; owner or ADMIN checked in controller |
| DELETE | `/api/users/{username}` | — | empty | ADMIN checked in controller |
| PUT | `/api/users/{username}/blacklist` | map with `blacklisted` boolean | empty | ADMIN checked in controller |
| GET | `/api/users/profile` | — | `UserProfileDTO` | Authenticated |
| POST | `/api/users/` | `User` JSON | `User` | ADMIN (`@PreAuthorize`) |
| GET | `/api/user/profile` | — | `UserProfileDTO` | Authenticated |
| PUT | `/api/user/profile` | `UserProfileDTO` JSON | `UserProfileDTO` | Authenticated |

Trailing slash variants declared by `@PostMapping({"", "/"})` are represented without the optional trailing slash. The product create route is explicitly declared with `/`.

## Source references

- Controllers: `backend/src/main/java/com/example/woodyzbackend/controller/`
- Security matchers and filter chain: `backend/src/main/java/com/example/woodyzbackend/config/SecurityConfig.java`
- DTO definitions: `backend/src/main/java/com/example/woodyzbackend/dto/`

## Findings and validation notes

- The order user-list route includes `{userId}` for compatibility, but `OrderController.getUserOrders` ignores that value and asks the service for the authenticated user's orders. Confirm frontend callers do not rely on the path value selecting another user; current behavior is safer than trusting it.
- Payment input validation must run before Stripe availability checks so malformed input yields 400 even when Stripe is not configured. This ordering is now covered by `PaymentControllerTest`.
- Several endpoints return JPA entities directly. Schema generation inspected serialized shapes for the exercised GET responses; this inventory alone is not a complete response or error contract.
- OpenAPI annotations now declare array responses for the order, support-ticket and coupon list endpoints. `UserProfileDTO.address` and `phone` are documented nullable, matching observed runtime responses.

## Generated contract status

- Added pinned `springdoc-openapi-webmvc-core` 1.8.0. Official v1 documentation identifies it as compatible with Spring Boot 2.x and describes `/v3/api-docs` and `/v3/api-docs.yaml`; this line is archived and the project marks 1.8.0 as end of open-source support, so treat it as a compatibility bridge, not a long-term platform choice.
- API docs are disabled by default through `springdoc.api-docs.enabled=${API_DOCS_ENABLED:false}`. Generation was explicitly enabled only for a local run using in-memory H2; the docs endpoint remained behind the existing authentication rule. The temporary account and database were discarded when the server stopped.
- Generated document is OpenAPI 3.0.1 with 39 paths, 47 operations, and 16 component schemas. The count includes both slash and no-slash variants for several endpoints; it excludes actuator and the `local-demo` profile route because they are not ordinary application mappings in that runtime.
- `OpenApiConfig` now adds a JWT bearer scheme and operation-level `x-woodyz-access` labels for public, authenticated, admin, and owner-or-admin routes. It adds a generic default error response because controllers do not declare a consistent structured error schema. This records access expectations but does not encode per-route role scopes or owner checks as enforceable OpenAPI security rules. Password appears only in login/signup request schemas; the serialized `User` schema omits password.
- Schemathesis 4.25.2 positive GET fuzzing passed 31/31 bounded cases across all 21 GET operations. Seven admin routes returned expected 403 responses with a USER token, and five detail routes returned 404 because there were no matching fixtures. The earlier `QUERY` 500 came from Schemathesis' separate coverage phase probing an undeclared method; that probe is tracked as an unsupported-method error-handling follow-up, not as a documented GET failure. The bounded successful report is [api/schemathesis-get-fuzzing-report.xml](api/schemathesis-get-fuzzing-report.xml); the earlier coverage report remains [api/schemathesis-report.xml](api/schemathesis-report.xml). Coverage phases can deliberately probe undocumented methods; see [Schemathesis coverage configuration](https://schemathesis.readthedocs.io/en/stable/reference/configuration/).
- Pact consumer and provider verification passed for `GET /api/products`, using the frontend's exported Axios client and a disposable local H2-backed Spring provider. The contract artifact is [pacts/woodyz-frontend-woodyz-backend.json](pacts/woodyz-frontend-woodyz-backend.json); tests are in [woodyz-frontend/tests/api.pact.test.mjs](woodyz-frontend/tests/api.pact.test.mjs). Provider verification is supported by Pact JS; see [Pact JS provider guide](https://docs.pact.io/implementation_guides/javascript/docs/provider).
- Scope limits: Schemathesis fuzzing covered GET operations only, used positive bounded fuzzing, and did not test POST/PUT/DELETE or stateful workflows. Pact covers one representative product-list interaction, not every frontend call. The five detail routes that returned 404 for generated IDs were subsequently verified separately with explicitly created disposable fixtures; all returned 200 with expected response shapes. The seven expected 403 responses remain authorization checks using a USER token. See [api/detail-fixture-check-report.json](api/detail-fixture-check-report.json).
- Current official references: [springdoc v1 documentation](https://springdoc.org/v1/index.html), [v1 module reference](https://springdoc.org/v1/modules.html), and [upstream compatibility table](https://github.com/springdoc/springdoc-openapi).
