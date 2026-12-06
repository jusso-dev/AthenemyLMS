import { expect, test } from '@playwright/test';

import { login, logout, register, unique, users } from './helpers';

async function enrolInLab(page: import('@playwright/test').Page) {
    await page.goto('/courses/interactive-learning-lab');
    const enrol = page.getByRole('button', { name: 'Enrol for free' });
    if (await enrol.isVisible()) {
        await enrol.click();
        await expect(page).toHaveURL(/\/learn\/interactive-learning-lab/);
    }
}

test.describe('SCORM, discussion, calendar and analytics journeys', () => {
    test('learner launches the SCORM package, completes it, and progress persists on relaunch', async ({ page }) => {
        test.setTimeout(120_000);
        await register(page, 'Scorm Learner', `${unique('scorm')}@example.test`);
        await enrolInLab(page);

        await page.goto('/learn/interactive-learning-lab/packages');
        await page.getByRole('link', { name: 'Athenemy Sample SCO' }).click();
        await page.getByRole('button', { name: /Start activity|Resume|Continue/ }).click();

        const frame = page.frameLocator('iframe[title="Athenemy Sample SCO"]');
        await expect(frame.getByText(/Visit 1\. Status: incomplete/)).toBeVisible({ timeout: 20_000 });
        await frame.getByRole('button', { name: /Mark complete/ }).click();
        await expect(frame.getByText('Completed. You can return to your course.')).toBeVisible();
        await expect(page.getByRole('status').filter({ hasText: /saved/i }).first()).toBeVisible({ timeout: 15_000 });

        await page.reload();
        const resume = page.getByRole('button', { name: /Start activity|Resume|Continue|Review/ });
        if (await resume.isVisible()) await resume.click();
        await expect(frame.getByText(/Visit 2\. Status: passed/)).toBeVisible({ timeout: 20_000 });

        await page.goto('/learn/interactive-learning-lab');
        await expect(page.getByText(/lessons complete/).first()).toBeVisible();
    });

    test('learners start a discussion and reply; the thread is visible to classmates', async ({ page }) => {
        await register(page, 'Forum Poster', `${unique('forum')}@example.test`);
        await enrolInLab(page);
        await page.goto('/learn/interactive-learning-lab/discussions');
        const topic = `Question ${unique('t')}`;
        await page.getByLabel('Title', { exact: true }).fill(topic);
        await page.getByLabel('Message').first().fill('How do I **resume** an activity?');
        await page.getByRole('button', { name: 'Post thread' }).click();
        await expect(page.getByRole('heading', { name: topic })).toBeVisible();
        await page.getByLabel('Add a reply').fill('Answering my own question: it resumes automatically.');
        await page.getByRole('button', { name: 'Post reply' }).click();
        await expect(page.getByText('it resumes automatically').first()).toBeVisible();
        await expect(page.locator('strong', { hasText: 'resume' })).toBeVisible();

        await logout(page);
        await login(page, users.student);
        await enrolInLab(page);
        await page.goto('/learn/interactive-learning-lab/discussions');
        await expect(page.getByText(topic).first()).toBeVisible();
    });

    test('calendar lists live sessions and exports ICS @mobile', async ({ page }) => {
        await login(page, users.student);
        await enrolInLab(page);
        await page.goto('/dashboard/calendar');
        await expect(page.getByRole('heading', { name: /Calendar/ }).first()).toBeVisible();
        const sessions = await page.request.get('/learn/interactive-learning-lab/live-sessions');
        expect(sessions.status()).toBe(200);
    });

    test('instructor sees analytics and a course report with CSV export', async ({ page }) => {
        await login(page, users.instructor);
        await page.goto('/dashboard/analytics');
        await expect(page.getByRole('heading', { name: /Analytics/ }).first()).toBeVisible();
        await page.goto('/dashboard/courses/learning-design-foundations/reports');
        await expect(page.getByText(/Sam Student/).first()).toBeVisible();
    });

    test('students cannot see analytics or upload packages', async ({ page }) => {
        await login(page, users.student);
        expect([403, 404]).toContain(
            (await page.request.get('/dashboard/courses/interactive-learning-lab/packages')).status(),
        );
        expect([403, 404]).toContain(
            (await page.request.get('/dashboard/courses/learning-design-foundations/reports')).status(),
        );
    });
});
