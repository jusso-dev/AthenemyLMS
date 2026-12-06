import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

import { login, users } from './helpers';

/** Every top-level page, grouped by who can see it. */
const publicPages = [
    '/',
    '/courses',
    '/courses/learning-design-foundations',
    '/about',
    '/pricing',
    '/certificates/verify',
    '/login',
    '/register',
    '/forgot-password',
];

const learnerPages = [
    '/dashboard',
    '/dashboard/my-courses',
    '/dashboard/calendar',
    '/dashboard/grades',
    '/dashboard/messages',
    '/dashboard/notifications',
    '/dashboard/notifications/preferences',
    '/dashboard/settings',
    '/dashboard/billing',
    '/learn/learning-design-foundations',
];

const instructorPages = ['/dashboard/courses', '/dashboard/library', '/dashboard/analytics', '/dashboard/restores'];

const adminPages = [
    '/dashboard/admin',
    '/dashboard/admin/users',
    '/dashboard/admin/organizations',
    '/dashboard/admin/health',
    '/dashboard/admin/logs',
    '/dashboard/admin/imports',
    '/dashboard/admin/lti-tools',
    '/dashboard/admin/message-reports',
    '/dashboard/admin/reports/active-users',
    '/dashboard/admin/reports/config-changes',
    '/dashboard/organization',
    '/dashboard/site',
    '/dashboard/automations',
    '/dashboard/commerce',
    '/dashboard/developer',
];

async function audit(page: Page, path: string) {
    const response = await page.goto(path);
    expect(response?.status(), `${path} loads`).toBeLessThan(400);
    await page.waitForLoadState('networkidle');
    const results = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']).analyze();
    const blocking = results.violations.filter(
        (violation) => violation.impact === 'critical' || violation.impact === 'serious',
    );

    expect(
        blocking.map((violation) => ({
            id: violation.id,
            impact: violation.impact,
            help: violation.help,
            targets: violation.nodes.slice(0, 5).map((node) => node.target.join(' ')),
        })),
        `${path} has no critical or serious accessibility violations`,
    ).toEqual([]);
}

test.describe('accessibility (axe-core): no critical or serious violations', () => {
    test('public pages', async ({ page }) => {
        for (const path of publicPages) await audit(page, path);
    });

    test('learner pages', async ({ page }) => {
        await login(page, users.student);
        for (const path of learnerPages) await audit(page, path);
    });

    test('teaching pages', async ({ page }) => {
        await login(page, users.instructor);
        for (const path of instructorPages) await audit(page, path);
    });

    test('admin pages', async ({ page }) => {
        await login(page, users.admin);
        for (const path of adminPages) await audit(page, path);
    });
});
