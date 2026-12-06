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

Build with `npm run build` (from this directory, after `npm install`). Types mirror
`/api/v1/openapi.json`; update `src/types.ts` when the spec changes. See `../examples` and
`../collections/athenemy` (Bruno).
