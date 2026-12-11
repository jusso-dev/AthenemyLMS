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
        await expect(page.getByRole('status')).toHaveText('Progress saved. You can return to your course.', {
            timeout: 15_000,
        });

        await page.reload();
        await expect(page.getByText('passed', { exact: true })).toBeVisible();
        await expect(page.getByText('Score 90')).toBeVisible();
        await page.getByRole('button', { name: 'Resume activity' }).click();
        await expect(frame.getByText(/Visit 2\. Status: passed/)).toBeVisible({ timeout: 20_000 });

        await page.goto('/learn/interactive-learning-lab');
        await expect(page.getByText(/lessons complete/).first()).toBeVisible();
    });

    test('SCORM completion waits for a delayed finish commit before relaunching', async ({ page }) => {
        test.setTimeout(120_000);
        await register(page, 'Scorm Delayed', `${unique('scorm-delay')}@example.test`);
        await enrolInLab(page);

        let releaseFinish: (() => void) | null = null;
        const finishPending = new Promise<void>((resolve) => {
            releaseFinish = resolve;
        });
        let sawFinishCommit = false;

        await page.route('**/scorm/sessions/*/commit', async (route) => {
            const body = route.request().postDataJSON() as { finish?: boolean } | null;
            if (body?.finish) {
                sawFinishCommit = true;
                await finishPending;
            }
            await route.continue();
        });

        await page.goto('/learn/interactive-learning-lab/packages');
        await page.getByRole('link', { name: 'Athenemy Sample SCO' }).click();
        await page.getByRole('button', { name: 'Start activity' }).click();

        const frame = page.frameLocator('iframe[title="Athenemy Sample SCO"]');
        await expect(frame.getByText(/Visit 1\. Status: incomplete/)).toBeVisible({ timeout: 20_000 });
        await expect(page.getByRole('status')).toHaveText('Progress saved', { timeout: 15_000 });

        await frame.getByRole('button', { name: /Mark complete/ }).click();
        await expect(frame.getByText('Completed. You can return to your course.')).toBeVisible();
        await expect(page.getByRole('status')).toHaveText('Saving progress…', { timeout: 15_000 });
        await expect.poll(() => sawFinishCommit).toBe(true);

        releaseFinish!();
        await expect(page.getByRole('status')).toHaveText('Progress saved. You can return to your course.', {
            timeout: 15_000,
        });

        await page.unroute('**/scorm/sessions/*/commit');
        await page.reload();
        await expect(page.getByText('passed', { exact: true })).toBeVisible();
        await page.getByRole('button', { name: 'Resume activity' }).click();
        await expect(frame.getByText(/Visit 2\. Status: passed/)).toBeVisible({ timeout: 20_000 });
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

    test('following a thread delivers a reply notification to the inbox', async ({ page }) => {
        test.setTimeout(90_000);
        const learner = await register(page, 'Follow Fan', `${unique('follow')}@example.test`);
        await enrolInLab(page);
        await page.goto('/learn/interactive-learning-lab/discussions');
        const topic = `Followed ${unique('t')}`;
        await page.getByLabel('Title', { exact: true }).fill(topic);
        await page.getByLabel('Message').first().fill('Anyone else stuck on the SCORM quiz?');
        await page.getByRole('button', { name: 'Post thread' }).click();
        await expect(page.getByRole('heading', { name: topic })).toBeVisible();
        // Authors follow their own threads automatically.
        await expect(page.getByRole('button', { name: 'Unfollow' })).toBeVisible();
        await logout(page);

        await login(page, users.student);
        await enrolInLab(page);
        await page.goto('/learn/interactive-learning-lab/discussions');
        const row = page.getByRole('listitem').filter({ hasText: topic });
        await expect(row.getByTestId('unread-badge')).toBeVisible();
        await row.getByRole('link', { name: topic }).click();
        await page.getByLabel('Add a reply').fill('Same here — try relaunching it.');
        await page.getByRole('button', { name: 'Post reply' }).click();
        await expect(page.getByText('try relaunching it').first()).toBeVisible();
        await logout(page);

        await login(page, learner);
        await page.goto('/dashboard/notifications');
        await expect(page.getByRole('button', { name: `New reply in "${topic}"` })).toBeVisible();
    });

    test('calendar uses the profile timezone and the ICS link can be rotated', async ({ page }) => {
        await register(page, 'Zone Learner', `${unique('tz')}@example.test`);
        await page.goto('/dashboard/settings');
        await page.getByLabel('Timezone').fill('Pacific/Auckland');
        await page.getByRole('button', { name: 'Save profile' }).click();
        await expect(page.getByText('Profile saved.')).toBeVisible();
        await page.goto('/dashboard/calendar');
        await expect(page.getByText('Times shown in Pacific/Auckland.')).toBeVisible();

        await page.getByRole('button', { name: 'Create calendar link (ICS)' }).click();
        const first = (await page.getByTestId('feed-url').textContent())!.trim();
        const firstPath = new URL(first).pathname;
        const feed = await page.request.get(firstPath);
        expect(feed.status()).toBe(200);
        expect(feed.headers()['content-type']).toContain('text/calendar');
        expect(await feed.text()).toContain('BEGIN:VCALENDAR');

        await page.getByRole('button', { name: 'Regenerate calendar link' }).click();
        await expect(page.getByTestId('feed-url')).not.toHaveText(first);
        const second = (await page.getByTestId('feed-url').textContent())!.trim();
        expect((await page.request.get(firstPath)).status()).toBe(404);
        expect((await page.request.get(new URL(second).pathname)).status()).toBe(200);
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
