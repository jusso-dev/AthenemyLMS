import { expect, test } from '@playwright/test';

import { register, unique, users, login } from './helpers';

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

    test('learner applies a coupon and takes the order bump with a simulated payment', async ({ page }) => {
        await register(page, 'Bump Buyer', `${unique('bump')}@example.test`);
        await page.goto('/courses/data-literacy-for-managers/checkout');
        await expect(page.getByText('Order summary')).toBeVisible();
        const simulated = await page.getByText('Development mode: payment will be simulated.').isVisible();
        test.skip(!simulated, 'Payment simulation is disabled in this environment (production config).');

        await page.getByLabel('Coupon code').fill('WELCOME20');
        await page.getByRole('button', { name: 'Apply' }).click();
        await expect(page.getByTestId('checkout-total')).toHaveText(/39\.20/);

        await page.getByRole('checkbox', { name: /Add Dashboards in a Day/ }).check();
        await expect(page.getByTestId('checkout-total')).toHaveText(/54\.20/);

        await page.getByRole('button', { name: /^Pay / }).click();
        await expect(page.getByText(/\$54\.20/)).toBeVisible();
        await page.getByRole('button', { name: 'Simulate successful payment' }).click();
        await expect(page.getByRole('link', { name: /Start Data Literacy for Managers/ })).toBeVisible({
            timeout: 20_000,
        });
        await expect(page.getByRole('link', { name: /Start Dashboards in a Day/ })).toBeVisible();

        await page.goto('/learn/dashboards-in-a-day');
        await expect(page.getByRole('heading', { name: 'Dashboards in a Day' })).toBeVisible();
    });

    test('learner subscribes to all access, then cancels and loses access', async ({ page }) => {
        await register(page, 'Subscriber', `${unique('sub')}@example.test`);
        await page.goto('/subscriptions/academy-all-access');
        await expect(page.getByRole('heading', { name: 'Academy All Access' })).toBeVisible();
        const simulated = await page.getByText('Development mode: payment will be simulated.').isVisible();
        test.skip(!simulated, 'Payment simulation is disabled in this environment (production config).');

        await page.getByRole('button', { name: /^Subscribe for / }).click();
        await page.getByRole('button', { name: 'Simulate successful subscription' }).click();
        await expect(page).toHaveURL(/\/dashboard\/billing/);
        await expect(page.getByRole('cell', { name: 'Academy All Access' })).toBeVisible();
        await expect(page.getByText('Active', { exact: true })).toBeVisible();

        await page.goto('/learn/data-literacy-for-managers');
        await expect(page.getByRole('heading', { name: 'Data Literacy for Managers' })).toBeVisible();

        await page.goto('/dashboard/billing');
        await page.getByRole('button', { name: 'Cancel subscription' }).click();
        await expect(page.getByText('Cancelled', { exact: true })).toBeVisible();
        const res = await page.request.get('/learn/data-literacy-for-managers');
        expect([403, 404]).toContain(res.status());
    });

    test('students cannot open the commerce admin', async ({ page }) => {
        await login(page, users.student);
        const res = await page.request.get('/dashboard/commerce');
        expect([403, 404]).toContain(res.status());
    });
});
