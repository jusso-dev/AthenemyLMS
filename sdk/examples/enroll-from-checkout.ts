// Server-side enrolment after an external checkout, plus an Athenemy webhook receiver.
// Usage: ATHENEMY_API_KEY=… ATHENEMY_WEBHOOK_SECRET=whsec_… npx tsx enroll-from-checkout.ts
import { createServer } from 'node:http';

import { Athenemy, verifyWebhook, WebhookSignatureError } from '../typescript/src/index.js';

const athenemy = new Athenemy({ apiKey: process.env.ATHENEMY_API_KEY!, baseUrl: process.env.ATHENEMY_BASE_URL });

createServer(async (request, response) => {
    const chunks: Buffer[] = [];
    for await (const chunk of request) chunks.push(chunk as Buffer);
    const body = Buffer.concat(chunks);

    if (request.url === '/checkout-completed') {
        // Your checkout provider's payload; verify its own signature first in production.
        const order = JSON.parse(body.toString('utf8')) as { order_id: string; email: string; course_id: number };
        const enrollment = await athenemy.enrollments.create(
            { course_id: order.course_id, email: order.email },
            { idempotencyKey: `checkout:${order.order_id}` },
        );
        response
            .writeHead(200, { 'content-type': 'application/json' })
            .end(JSON.stringify({ enrollment_id: enrollment.id }));
        return;
    }

    if (request.url === '/athenemy-webhooks') {
        try {
            const event = verifyWebhook(
                process.env.ATHENEMY_WEBHOOK_SECRET!,
                request.headers['athenemy-signature'] as string,
                body,
            );
            console.log(`Received ${event.type} (${event.id})`);
            response.writeHead(204).end();
        } catch (error) {
            response.writeHead(error instanceof WebhookSignatureError ? 400 : 500).end();
        }
        return;
    }

    response.writeHead(404).end();
}).listen(3001, () => console.log('Listening on http://localhost:3001'));
