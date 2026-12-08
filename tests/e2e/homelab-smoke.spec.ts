import { expect, test, type Page } from '@playwright/test';

import { e2eUsers, login, logout } from './helpers';

async function visitCleanly(page: Page, paths: string[]) {
    const pageErrors: string[] = [];
    const serverErrors: string[] = [];

    const onPageError = (err: Error) => pageErrors.push(err.message);
    const onResponse = (res: { status: () => number; url: () => string }) => {
        if (res.status() >= 500) {
            serverErrors.push(`${res.status()} ${res.url()}`);
        }
    };

    page.on('pageerror', onPageError);
    page.on('response', onResponse);

    try {
        for (const path of paths) {
            const response = await page.goto(path);
            expect(response?.status(), `${path} loads cleanly`).toBeLessThan(400);
            await page.waitForLoadState('networkidle');
        }
    } finally {
        page.off('pageerror', onPageError);
        page.off('response', onResponse);
    }

    expect(pageErrors, 'no uncaught page errors').toEqual([]);
    expect(serverErrors, 'no 5xx server responses').toEqual([]);
}

test.describe('homelab smoke with dedicated dummy E2E credentials', () => {
    test('health endpoint reports OK @mobile', async ({ request }) => {
        const res = await request.get('/up');
        expect(res.status()).toBe(200);
    });

    test('dummy E2E student logs in, opens enrolled course and logs out @mobile', async ({ page }) => {
        await login(page, e2eUsers.student);
        await visitCleanly(page, [
            '/dashboard',
            '/dashboard/my-courses',
            '/courses',
            '/learn/learning-design-foundations',
        ]);
        await expect(page.getByRole('heading', { level: 1 }).first()).toBeVisible();
        await logout(page);
    });

    test('dummy E2E instructor logs in, accesses teaching views and logs out', async ({ page }) => {
        await login(page, e2eUsers.instructor);
        await visitCleanly(page, ['/dashboard', '/dashboard/courses', '/dashboard/library', '/dashboard/analytics']);
        await logout(page);
    });

    test('dummy E2E admin logs in, accesses admin health & user views and logs out', async ({ page }) => {
        await login(page, e2eUsers.admin);
        await visitCleanly(page, [
            '/dashboard',
            '/dashboard/admin',
            '/dashboard/admin/health',
            '/dashboard/admin/users',
            '/dashboard/organization',
        ]);
        await logout(page);
    });
});
