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
