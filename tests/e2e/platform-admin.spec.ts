import { writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { expect, test, type Page } from '@playwright/test';

import { login, logout, unique, users } from './helpers';

test.describe('M5 platform and admin features', () => {
    test('a student and instructor message each other with unread counts', async ({ browser }) => {
        const studentContext = await browser.newContext();
        const instructorContext = await browser.newContext();
        const student = await studentContext.newPage();
        const instructor = await instructorContext.newPage();
        const text = `Hello from e2e ${unique('msg')}`;

        await login(student, users.student);
        await student.goto('/dashboard/messages');
        await student.getByRole('checkbox', { name: users.instructor.name }).check();
        await student.getByRole('button', { name: 'Start conversation' }).click();
        await expect(student).toHaveURL(/\/dashboard\/messages\/\d+/);
        await student.getByLabel('Message', { exact: true }).fill(text);
        await student.getByRole('button', { name: 'Send' }).click();
        await expect(student.getByRole('log').getByText(text)).toBeVisible();

        await login(instructor, users.instructor);
        const messagesLink = instructor
            .getByRole('navigation', { name: 'Dashboard' })
            .getByRole('link', { name: /Messages/ });
        await expect(messagesLink).toContainText(/\d/);
        await messagesLink.click();
        await instructor
            .getByRole('link', { name: new RegExp(users.student.name) })
            .first()
            .click();
        await expect(instructor.getByRole('log').getByText(text)).toBeVisible();

        const reply = `Reply ${unique('re')}`;
        await instructor.getByLabel('Message', { exact: true }).fill(reply);
        await instructor.getByRole('button', { name: 'Send' }).click();
        await expect(student.getByRole('log').getByText(reply)).toBeVisible({ timeout: 15_000 });

        await studentContext.close();
        await instructorContext.close();
    });

    test('admin previews a CSV user upload with row errors, then commits it', async ({ page }) => {
        const email = `${unique('bulk')}@example.test`;
        const file = join(tmpdir(), `${unique('users')}.csv`);
        writeFileSync(
            file,
            `email,name,course,course_role\n${email},Bulk Learner,learning-design-foundations,student\nnot-an-email,Broken,,\n`,
        );

        await login(page, users.admin);
        await page.goto('/dashboard/admin/imports');
        await page.getByLabel('What are you importing?').selectOption('users');
        await page.getByLabel('CSV file').setInputFiles(file);
        await page.getByRole('button', { name: 'Preview import' }).click();

        await expect(page.getByRole('heading', { name: /Preview:/ })).toBeVisible();
        await expect(page.getByRole('list', { name: 'Row errors' })).toContainText('Row 3');
        await expect(page.getByRole('table', { name: /Planned users changes/ })).toContainText(email);
        await page.getByRole('button', { name: 'Commit 1 row' }).click();

        await expect(page.getByText('1 of 2 rows processed').or(page.getByText('2 of 2 rows processed'))).toBeVisible();
        await expect(page.getByText('completed', { exact: true })).toBeVisible();
        await page.goto(`/dashboard/admin/users?search=${encodeURIComponent(email)}`);
        await expect(page.getByText(email)).toBeVisible();
    });

    test('a course backup restores into a new draft course', async ({ page }) => {
        await login(page, users.instructor);
        await page.goto('/dashboard/courses/learning-design-foundations/backups');
        await page.getByRole('button', { name: 'Back up course' }).click();
        const download = page.getByRole('link', { name: /Download/ }).first();
        await expect(download).toBeVisible({ timeout: 30_000 });

        const [file] = await Promise.all([page.waitForEvent('download'), download.click()]);
        const archive = join(tmpdir(), `${unique('backup')}.zip`);
        await file.saveAs(archive);

        await page.goto('/dashboard/restores');
        await page.getByLabel('Backup file').setInputFiles(archive);
        await page.getByRole('button', { name: 'Restore' }).click();
        await expect(page).toHaveURL(/\/dashboard\/restores\/\d+/);
        await expect(page.getByText('completed', { exact: true })).toBeVisible({ timeout: 30_000 });
        await expect(page.getByText('Sections').first()).toBeVisible();
        await page.getByRole('link', { name: /^Open / }).click();
        await expect(page).toHaveURL(/\/dashboard\/courses\/.+\/edit/);
    });

    test('a learner switches the interface to Spanish and back', async ({ page }) => {
        await login(page, users.student);
        try {
            await chooseLanguage(page, 'es');
            await expect(page.getByRole('heading', { name: 'Ajustes' })).toBeVisible();
            await expect(page.locator('html')).toHaveAttribute('lang', 'es');

            await page.goto('/dashboard');
            await expect(page.getByRole('heading', { name: 'Panel' })).toBeVisible();
            await expect(page.getByRole('link', { name: 'Mis cursos', exact: true })).toBeVisible();
            await expect(page.getByRole('heading', { name: 'Cronología' })).toBeVisible();
        } finally {
            await chooseLanguage(page, 'en');
        }
        await expect(page.getByRole('heading', { name: 'Settings' })).toBeVisible();
    });

    test('the RTL pseudo-locale flips document direction without breaking the layout', async ({ page }) => {
        await login(page, users.student);
        try {
            await chooseLanguage(page, 'ar');
            await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');

            for (const path of ['/dashboard', '/dashboard/messages', '/courses']) {
                await page.goto(path);
                const overflow = await page.evaluate(
                    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
                );
                expect(overflow, `${path} has no horizontal overflow in RTL`).toBeLessThanOrEqual(1);
            }
        } finally {
            await chooseLanguage(page, 'en');
        }
        await expect(page.locator('html')).toHaveAttribute('dir', 'ltr');
    });

    test('the dashboard timeline filters upcoming and overdue work', async ({ page }) => {
        await login(page, users.student);
        await page.goto('/dashboard');
        const timeline = page.getByRole('heading', { name: 'Timeline' });
        await expect(timeline).toBeVisible();
        const range = page.getByRole('navigation', { name: 'Timeline range' });
        await range.getByRole('link', { name: 'Next 30 days' }).click();
        await expect(page).toHaveURL(/timeline=next30/);
        await expect(range.getByRole('link', { name: 'Next 30 days' })).toHaveAttribute('aria-current', 'page');
        await range.getByRole('link', { name: 'Overdue' }).click();
        await expect(page).toHaveURL(/timeline=overdue/);
    });

    test('site admins see health, logs and live logs', async ({ page }) => {
        await login(page, users.admin);
        await page.goto('/dashboard/admin/health');
        await expect(page.getByRole('heading', { name: 'Health' })).toBeVisible();
        await expect(page.getByText('Queue', { exact: true })).toBeVisible();
        await page.getByRole('link', { name: 'Live logs' }).click();
        await expect(page).toHaveURL(/live=1/);
        await expect(page.getByText(/entries in the last 5 minutes/)).toBeVisible();
        await logout(page);

        await login(page, users.student);
        expect((await page.request.get('/dashboard/admin/health')).status()).toBe(403);
    });
});

/** Picks a language by its code so it works whatever language the page is currently in. */
async function chooseLanguage(page: Page, code: string) {
    await page.goto('/dashboard/settings');
    await page.locator('#locale').selectOption(code);
    await page.locator('#language button[type=submit]').click();
    await expect(page.locator('html')).toHaveAttribute('lang', code);
}
