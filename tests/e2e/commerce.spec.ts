import { expect, test } from '@playwright/test';

import { login, register, unique, users } from './helpers';

test.describe('commerce journeys', () => {
    test('learner buys a paid course, gets enrolled, and sees the purchase in billing', async ({ page }) => {
        const learner = await register(page, 'Paying Learner', `${unique('buyer')}@example.test`);

        await page.goto('/courses/data-literacy-for-managers');
        await page.getByRole('link', { name: /Buy course/ }).click();
        await expect(page.getByText('Order summary')).toBeVisible();

        const simulated = await page.getByText('Development mode: payment will be simulated.').isVisible();
        test.skip(!simulated, 'Payment simulation is disabled in this environment (production config).');

        await page.getByRole('button', { name: /^Pay / }).click();
        await page.getByRole('button', { name: 'Simulate successful payment' }).click();
        await expect(page.getByRole('link', { name: /Start Data Literacy for Managers/ })).toBeVisible({
            timeout: 20_000,
        });

        await page.goto('/learn/data-literacy-for-managers');
        await expect(page.getByRole('heading', { name: 'Data Literacy for Managers' })).toBeVisible();

        await page.goto('/dashboard/billing');
        await expect(page.getByText('Data Literacy for Managers').first()).toBeVisible();
        expect(learner.email).toContain('@');
    });

    test('checkout without Stripe shows a clear state and never enrols for free', async ({ page }) => {
        await register(page, 'Window Shopper', `${unique('shop')}@example.test`);
        await page.goto('/courses/data-literacy-for-managers/checkout');
        await expect(page.getByText('Order summary')).toBeVisible();
        const res = await page.request.get('/learn/data-literacy-for-managers');
        expect([403, 404]).toContain(res.status());
    });

    test('guests are asked to log in before checkout', async ({ page }) => {
        await page.goto('/courses/data-literacy-for-managers/checkout');
        await expect(page).toHaveURL(/\/login$/);
    });

    test('students cannot open the commerce admin', async ({ page }) => {
        await login(page, users.student);
        const res = await page.request.get('/dashboard/commerce');
        expect([403, 404]).toContain(res.status());
    });
});
