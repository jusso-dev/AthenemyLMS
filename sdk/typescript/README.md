# @athenemy/sdk

Typed, dependency-free `fetch` client for the Athenemy API (`/api/v1`), with webhook verification.

```ts
import { Athenemy, AthenemyError } from '@athenemy/sdk';

const athenemy = new Athenemy({ apiKey: process.env.ATHENEMY_API_KEY!, baseUrl: 'https://lms.example.com/api/v1' });

const { organization } = await athenemy.me.get();
for await (const course of athenemy.courses.list({ status: 'published' })) console.log(course.title);
await athenemy.enrollments.create({ course_id: 42, email: 'learner@example.com' });
```

Errors throw `AthenemyError` with `status`, `code`, `message`, `requestId`, and `fields`.
Idempotent requests retry on `429`/`5xx`, honouring `Retry-After`.

```ts
import { verifyWebhook } from '@athenemy/sdk/webhooks';

const event = verifyWebhook(secret, request.headers['athenemy-signature'], rawBody);
```

Write methods accept `{ idempotencyKey }`; the server stores the first response for 24 hours and
replays it for retries with the same key and body (`409` if the body differs).

Build with `npm run build` (from this directory, after `npm install`).

Resource types are **generated** from the OpenAPI document into `src/generated.ts` (and the spec is
snapshotted to `../openapi.json`). After changing `src/support/developer/openapi.rs`, run from the
repository root:

```sh
npm run sdk:generate   # regenerate from `cargo run -- developer:openapi`
npm run sdk:check      # CI drift check: fails if generated files differ, then typechecks SDK + examples
```

Set `OPENAPI_SPEC=path/to/openapi.json` to generate from a saved spec instead of running cargo.
See `../examples` and `../collections/athenemy` (Bruno).
