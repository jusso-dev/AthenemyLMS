import { createHmac } from 'node:crypto';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';

import { expect, test } from '@playwright/test';

import { latestMailTo, login, logout, register, unique, users } from './helpers';

test.describe('developer platform and automation journeys', () => {
    test('org owner creates a scoped API key and uses it against the public API', async ({ page, request }) => {
        await login(page, users.admin);
        await page.goto('/dashboard/developer');
        const name = `E2E key ${unique('k')}`;
        await page.getByLabel('Name').fill(name);
        await page.getByRole('checkbox', { name: /courses:read/ }).check();
        await page.getByRole('button', { name: 'Create key' }).click();
        const key = (await page.getByLabel('Your new API key').textContent())?.trim() ?? '';
        expect(key).toMatch(/^ath_live_/);

        const auth = { Authorization: `Bearer ${key}` };
        const me = await request.get('/api/v1/me', { headers: auth });
        expect(me.status()).toBe(200);
        expect(me.headers()['x-request-id']).toBeTruthy();

        const courses = await request.get('/api/v1/courses', { headers: auth });
        expect(courses.status()).toBe(200);
        const body = await courses.json();
        expect(JSON.stringify(body)).toContain('learning-design-foundations');

        const denied = await request.get('/api/v1/enrollments', { headers: auth });
        expect(denied.status()).toBe(403);
        expect((await denied.json()).error.code).toBeTruthy();

        const anonymous = await request.get('/api/v1/me');
        expect(anonymous.status()).toBe(401);

        const spec = await request.get('/api/v1/openapi.json');
        expect(spec.status()).toBe(200);
        expect((await spec.json()).openapi).toMatch(/^3\.1/);

        await page.goto('/dashboard/developer/docs');
        await expect(page.getByRole('navigation', { name: 'API sections' })).toBeVisible();
    });

    test('enrolling in an academy course triggers the welcome automation email', async ({ page }) => {
        const learner = await register(page, 'Automation Learner', `${unique('auto')}@example.test`);
        await page.goto('/courses/writing-for-the-web');
        await page.getByRole('button', { name: 'Enrol for free' }).click();
        await expect(page).toHaveURL(/\/learn\/writing-for-the-web/);

        const mail = await latestMailTo(learner.email, /You're enrolled in Writing for the Web/);
        expect(mail.Subject).toContain('Writing for the Web');
        await logout(page);

        await login(page, users.admin);
        await page.goto('/dashboard/automations');
        await expect(page.getByText(/Enabled/).first()).toBeVisible();
    });

    test('learners see the notifications inbox; students cannot open developer settings', async ({ page }) => {
        await login(page, users.student);
        await page.goto('/dashboard/notifications');
        await expect(page.getByRole('heading', { name: /Notifications/ }).first()).toBeVisible();
        expect([403, 404]).toContain((await page.request.get('/dashboard/developer')).status());
        expect([403, 404]).toContain((await page.request.get('/dashboard/automations')).status());
    });
});

test.describe('developer platform gaps (#41, #50, #53)', () => {
    test('webhook test event reaches a local receiver and the delivery log shows success', async ({
        page,
        baseURL,
    }) => {
        const host = new URL(baseURL ?? 'http://127.0.0.1').hostname;
        test.skip(
            !['127.0.0.1', 'localhost'].includes(host),
            'The loopback receiver is only reachable (and only allow-listed) when the app runs on this machine.',
        );
        const received: { headers: Record<string, string | string[] | undefined>; body: string }[] = [];
        const server = createServer((request, response) => {
            const chunks: Buffer[] = [];
            request.on('data', (chunk: Buffer) => chunks.push(chunk));
            request.on('end', () => {
                received.push({ headers: request.headers, body: Buffer.concat(chunks).toString('utf8') });
                response.writeHead(204).end();
            });
        });
        await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
        const { port } = server.address() as AddressInfo;

        try {
            await login(page, users.admin);
            await page.goto('/dashboard/developer');
            await page.getByLabel('Endpoint URL').fill(`http://127.0.0.1:${port}/athenemy-${unique('h')}`);
            await page.getByRole('button', { name: 'Add endpoint' }).click();
            const secret = (await page.getByLabel('Webhook signing secret').textContent())?.trim() ?? '';
            expect(secret).toMatch(/^whsec_/);

            await page.getByRole('link', { name: new RegExp(`127\\.0\\.0\\.1:${port}`) }).click();
            await page.getByRole('button', { name: 'Send test event' }).click();
            await expect(page.getByText(/Test event delivered — endpoint responded HTTP 204/)).toBeVisible();
            await expect(page.getByRole('table').getByText('delivered', { exact: true }).first()).toBeVisible();
            await expect(page.getByRole('row').filter({ hasText: 'endpoint.test' }).first()).toContainText('HTTP 204');

            expect(received).toHaveLength(1);
            expect(received[0].headers['athenemy-event']).toBe('endpoint.test');
            const header = String(received[0].headers['athenemy-signature']);
            const [, t, v1] = /t=(\d+),v1=([0-9a-f]+)/.exec(header) ?? [];
            const expected = createHmac('sha256', secret).update(`${t}.${received[0].body}`).digest('hex');
            expect(v1).toBe(expected);
        } finally {
            server.close();
        }
    });

    test('admin adds a recipe preset, tests it, and opens a run detail page', async ({ page }) => {
        await login(page, users.admin);
        await page.goto('/dashboard/automations');
        await page.getByRole('button', { name: 'Add recipe: Congratulate on completion' }).click();
        await expect(page.getByText(/Added “Congratulate on completion”/)).toBeVisible();

        await page.getByRole('button', { name: 'Test recipe Congratulate on completion' }).last().click();
        const result = page.getByRole('status', { name: 'Recipe test result' });
        await expect(result).toContainText('nothing was sent');
        await expect(result).toContainText('Congratulations on completing');
        await logout(page);

        await register(page, 'Run Detail Learner', `${unique('run')}@example.test`);
        await page.goto('/courses/writing-for-the-web');
        await page.getByRole('button', { name: 'Enrol for free' }).click();
        await expect(page).toHaveURL(/\/learn\/writing-for-the-web/);
        await logout(page);

        await login(page, users.admin);
        await page.goto('/dashboard/automations/runs');
        await expect(page.getByRole('heading', { name: 'Automation runs' })).toBeVisible();
        await page.getByLabel('Status').selectOption('succeeded');
        await page.getByRole('button', { name: 'Apply filters' }).click();
        await expect(page).toHaveURL(/status=succeeded/);
        await page
            .getByRole('link', { name: /^#\d+ · / })
            .first()
            .click();
        await expect(page.getByRole('heading', { name: /Run #\d+/ })).toBeVisible();
        await expect(page.getByText('Triggering event')).toBeVisible();
        await expect(page.getByLabel('Event payload')).toContainText('"course"');
        await expect(page.getByRole('heading', { name: 'Delivered notifications' })).toBeVisible();
    });

    test('Idempotency-Key replays the stored response and the API log records it', async ({ page, request }) => {
        await login(page, users.admin);
        await page.goto('/dashboard/developer');
        await page.getByLabel('Name').fill(`E2E idem ${unique('k')}`);
        await page.getByRole('checkbox', { name: /webhooks:write/ }).check();
        await page.getByRole('button', { name: 'Create key' }).click();
        const key = (await page.getByLabel('Your new API key').textContent())?.trim() ?? '';
        const headers = { Authorization: `Bearer ${key}`, 'Idempotency-Key': unique('idem') };
        const body = { url: `https://hooks.example.com/${unique('e2e')}` };

        const first = await request.post('/api/v1/webhook-endpoints', { headers, data: body });
        expect(first.status()).toBe(201);
        const created = await first.json();
        expect(created.data.signing_secret).toMatch(/^whsec_/);

        const replay = await request.post('/api/v1/webhook-endpoints', { headers, data: body });
        expect(replay.status()).toBe(201);
        expect(replay.headers()['idempotent-replayed']).toBe('true');
        expect((await replay.json()).data.id).toBe(created.data.id);

        const conflict = await request.post('/api/v1/webhook-endpoints', {
            headers,
            data: { url: 'https://hooks.example.com/other' },
        });
        expect(conflict.status()).toBe(409);
        expect((await conflict.json()).error.code).toBe('idempotency_key_reused');

        await page.goto('/dashboard/developer/api-logs');
        await expect(page.getByRole('heading', { name: 'API request logs' })).toBeVisible();
        await expect(page.getByText('idempotent replay').first()).toBeVisible();

        const deleted = await request.delete(`/api/v1/webhook-endpoints/${created.data.id}`, {
            headers: { Authorization: `Bearer ${key}` },
        });
        expect(deleted.status()).toBe(204);
    });
});
