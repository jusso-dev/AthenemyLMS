import { expect, test, type Page } from '@playwright/test';

import { login, logout, register, unique, users } from './helpers';

async function completeCourse(page: Page, slug: string) {
    await page.goto(`/courses/${slug}`);
    await page.getByRole('button', { name: 'Enrol for free' }).click();
    await expect(page).toHaveURL(new RegExp(`/learn/${slug}`));
    await page.getByRole('link', { name: /Start course/ }).click();
    for (let i = 0; i < 15; i++) {
        await expect(page).toHaveURL(/\/lessons\//);
        const complete = page.getByRole('button', { name: 'Mark lesson complete' });
        if (await complete.isVisible()) {
            await Promise.all([
                page.waitForResponse((r) => r.url().includes('/completion') && r.request().method() === 'POST'),
                complete.click(),
            ]);
            await expect(complete).toBeHidden();
            await page.waitForLoadState('networkidle');
        }
        const next = page.getByRole('navigation', { name: 'Lesson navigation' }).getByRole('link', { name: /Next/ });
        if ((await next.count()) === 0) break;
        const current = page.url();
        await next.click();
        await expect(page).not.toHaveURL(current);
    }
}

/** Waits for the queued achievement listener when the server runs a real queue worker. */
async function expectEventually(page: Page, url: string, text: string | RegExp) {
    await expect(async () => {
        await page.goto(url);
        await expect(page.getByText(text).first()).toBeVisible({ timeout: 1_000 });
    }).toPass({ timeout: 30_000 });
}

test.describe('badges, competencies and learning plans', () => {
    test('teacher creates a course-completion badge; a learner earns it and the public assertion verifies', async ({
        page,
    }) => {
        test.setTimeout(180_000);
        const badgeName = `Web Writer ${unique('b')}`;

        await login(page, users.instructor);
        await page.goto('/dashboard/courses/writing-for-the-web/badges');
        await expect(page.getByRole('navigation', { name: 'Course management' })).toBeVisible();
        await page.getByLabel('Badge name').fill(badgeName);
        await page.getByLabel('Description').fill('Finished Writing for the Web.');
        await page.getByLabel('How to earn it').fill('Complete every lesson in Writing for the Web.');
        await expect(page.getByLabel('Criterion 1')).toHaveValue('course_completion');
        await expect(page.getByLabel('Course', { exact: true })).toHaveValue(/\d+/);
        await page.getByRole('button', { name: 'Create badge' }).click();
        await expect(page).toHaveURL(/\/dashboard\/badges\/\d+$/);
        await expect(page.getByRole('heading', { name: badgeName })).toBeVisible();
        await logout(page);

        const learner = await register(page, 'Bea Badger', `${unique('badger')}@example.test`);
        await completeCourse(page, 'writing-for-the-web');

        await expectEventually(page, '/dashboard/my-badges', badgeName);
        await page.goto('/dashboard');
        await expect(page.getByRole('heading', { name: 'Badges earned' })).toBeVisible();
        await expect(page.getByRole('link', { name: new RegExp(badgeName) })).toBeVisible();

        await page.goto('/dashboard/notifications');
        await expect(page.getByText(`You earned the ${badgeName} badge`).first()).toBeVisible();

        await page.goto('/dashboard/my-badges');
        await page.getByRole('link', { name: badgeName }).click();
        await expect(page.getByLabel('Public verification link')).toHaveValue(/\/badges\/assertions\/[0-9a-f-]{36}$/);
        const publicUrl = await page.getByLabel('Public verification link').inputValue();
        const download = await page.request.get(`${publicUrl}/image`);
        expect(download.status()).toBe(200);
        expect(download.headers()['content-type']).toMatch(/image\/(svg\+xml|png)/);
        expect(await download.text()).toContain('openbadges');
        await logout(page);

        // Anyone can verify it, and verifiers get the hosted JSON-LD.
        await page.goto(new URL(publicUrl).pathname);
        await expect(page.getByRole('status')).toHaveText(/Verified badge/);
        await expect(page.getByRole('heading', { name: badgeName })).toBeVisible();
        await expect(page.getByText('Bea B.')).toBeVisible();
        expect(learner.email).not.toBe('');
        await expect(page.getByText(learner.email)).toHaveCount(0);

        const json = await page.request.get(new URL(publicUrl).pathname, { headers: { accept: 'application/json' } });
        expect(json.status()).toBe(200);
        expect(json.headers()['content-type']).toContain('application/ld+json');
        const assertion = await json.json();
        expect(assertion['@context']).toBe('https://w3id.org/openbadges/v2');
        expect(assertion.type).toBe('Assertion');
        expect(assertion.verification.type).toBe('hosted');
        expect(assertion.recipient.hashed).toBe(true);

        const badgeClass = await page.request.get(new URL(assertion.badge).pathname);
        expect((await badgeClass.json()).name).toBe(badgeName);
    });

    test('admin builds a framework and plan; a rating completes it and the learner sees their progress', async ({
        page,
    }) => {
        test.setTimeout(150_000);
        const code = unique('FW').toUpperCase();
        const planName = `Onboarding ${code}`;
        const learner = users.student;

        await login(page, users.admin);
        await page.goto('/dashboard/competencies');
        await page.getByLabel('Name', { exact: true }).fill(`Communication ${code}`);
        await page.getByLabel('ID number').fill(code);
        await page.getByRole('button', { name: 'Create framework' }).click();
        await expect(page).toHaveURL(/\/dashboard\/competencies\/\d+$/);
        const frameworkUrl = page.url();
        await page.getByLabel('Short name').fill('Write clear emails');
        await page.getByLabel('ID number').fill(`${code}-1`);
        await page.getByRole('button', { name: 'Add competency' }).click();
        await expect(page.getByRole('list', { name: 'Competency tree' }).getByText('Write clear emails')).toBeVisible();
        const exportCsv = await page.request.get(`${frameworkUrl}/export`);
        expect(exportCsv.status()).toBe(200);
        expect(await exportCsv.text()).toContain(`${code}-1`);

        await page.goto('/dashboard/learning-plans/templates');
        await page.getByLabel('Name', { exact: true }).fill(planName);
        await page.getByLabel('Filter competencies').fill(code);
        await page.getByRole('checkbox', { name: new RegExp(`${code}-1 Write clear emails`) }).check();
        await page.getByRole('button', { name: 'Create template' }).click();
        await expect(page).toHaveURL(/\/dashboard\/learning-plans\/templates\/\d+$/);

        await page.getByLabel('Members').selectOption({ label: `${learner.name} (${learner.email})` });
        await page.getByRole('button', { name: 'Assign plan' }).click();
        await expect(page.getByText('Assigned 1 plan.')).toBeVisible();
        await page.getByRole('link', { name: learner.name }).click();
        await expect(page.getByText('0 of 1 competencies proficient')).toBeVisible();
        const planUrl = page.url();
        await logout(page);

        await login(page, learner);
        await page.goto('/dashboard');
        await expect(page.getByRole('heading', { name: 'Learning plans' })).toBeVisible();
        await page.goto('/dashboard/learning-plans');
        await page.getByRole('link', { name: planName }).click();
        await expect(page.getByText('Write clear emails')).toBeVisible();
        await page.getByLabel('Add a comment').fill('Can we review this next week?');
        await page.getByRole('button', { name: 'Post comment' }).click();
        await expect(page.getByText('Can we review this next week?')).toBeVisible();
        await logout(page);

        await login(page, users.admin);
        await page.goto(planUrl);
        await expect(page.getByText('Can we review this next week?')).toBeVisible();
        await page.getByRole('button', { name: /^Rate/ }).click();
        await page.getByLabel('Rating').selectOption({ label: 'Competent (proficient)' });
        await page.getByLabel('Evidence note').fill('Great handover emails.');
        await page.getByRole('button', { name: 'Save rating' }).click();
        await expect(page.getByText('1 of 1 competencies proficient')).toBeVisible();
        await expect(page.getByText('Complete', { exact: true }).first()).toBeVisible();
        await logout(page);

        await login(page, learner);
        await page.goto(planUrl);
        await expect(page.getByText('1 of 1 competencies proficient')).toBeVisible();
        await page.getByText(/Evidence \(/).click();
        await expect(page.getByText('Great handover emails.')).toBeVisible();
    });
});
