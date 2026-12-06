import { expect, test } from '@playwright/test';

import { login, logout, register, unique, users } from './helpers';

test.describe('instructor authoring journeys', () => {
    test('instructor creates, builds, publishes a course; a learner enrols; instructor sees the participant', async ({
        page,
    }) => {
        test.setTimeout(150_000);
        const title = `E2E Course ${unique('c')}`;

        await login(page, users.instructor);
        await page.goto('/dashboard/courses/create');
        await page.getByLabel('Title', { exact: true }).fill(title);
        await page.getByLabel('Subtitle').fill('Made by the end-to-end suite');
        await page.getByLabel('Description').fill('A course created in a browser test to prove authoring works.');
        await page.getByRole('button', { name: 'Create draft course' }).click();
        await expect(page).toHaveURL(/\/dashboard\/courses\/[^/]+\/(edit|curriculum)/);
        const base = page.url().replace(/\/(edit|curriculum).*$/, '');

        // Publishing is blocked until there is content.
        await page.goto(`${base}/edit`);
        await expect(page.getByRole('button', { name: 'Publish', exact: true })).toBeDisabled();

        await page.goto(`${base}/curriculum`);
        await page.getByLabel('Title', { exact: true }).fill('Week 1');
        await page.getByRole('button', { name: 'Add section' }).click();
        await expect(page.getByText('Week 1').first()).toBeVisible();

        await page.getByLabel('New lesson in Week 1').fill('Hello world');
        await page.getByRole('button', { name: 'Lesson' }).first().click();
        await expect(page.getByText('Lesson added.')).toBeVisible();
        await expect(page.getByLabel('Lesson title')).toHaveValue('Hello world');
        await page
            .getByLabel('Lesson content (Markdown)')
            .fill('# Welcome\n\nThis is **bold** text.\n\n<script>alert(1)</script>');
        await page.getByRole('button', { name: /Save lesson|Saved/ }).click();
        await expect(page.getByRole('button', { name: 'Saved' })).toBeVisible();

        await page.goto(`${base}/edit`);
        await page.getByRole('button', { name: 'Publish', exact: true }).click();
        await expect(page.getByText('Course published.')).toBeVisible();
        await expect(page.getByRole('button', { name: 'Unpublish' })).toBeVisible();

        await page.goto('/dashboard/courses');
        await expect(page.getByText(title).first()).toBeVisible();
        await logout(page);

        // A learner finds it in the catalogue and enrols.
        const learner = await register(page, 'Authoring Learner', `${unique('al')}@example.test`);
        await page.goto('/courses');
        await page.getByLabel('Search').fill(title);
        await page.getByRole('button', { name: 'Search' }).click();
        await page
            .getByRole('link', { name: new RegExp(title) })
            .first()
            .click();
        await page.getByRole('button', { name: 'Enrol for free' }).click();
        await expect(page).toHaveURL(/\/learn\//);
        await page.getByRole('link', { name: /Start course/ }).click();
        await expect(page.locator('strong', { hasText: 'bold' })).toBeVisible();
        expect(await page.locator('article script').count()).toBe(0);
        await logout(page);

        await login(page, users.instructor);
        await page.goto(`${base}/participants`);
        await expect(page.getByText(learner.email).first()).toBeVisible();
    });

    test('instructor adopts a starter template from the course library', async ({ page }) => {
        await login(page, users.instructor);
        await page.goto('/dashboard/library');
        await page.getByRole('button', { name: 'Use template' }).first().click();
        await page.getByLabel('Create for').selectOption({ label: 'Personal (no organisation)' });
        await page.getByRole('button', { name: 'Create draft course' }).click();
        await expect(page).toHaveURL(/\/dashboard\/courses\/[^/]+\/(edit|curriculum)/);
    });

    test('academy admin adopts a required library course and current members are auto-enrolled', async ({ page }) => {
        test.setTimeout(120_000);
        await login(page, users.admin);
        await page.goto('/dashboard/library?q=Password');
        await page.getByRole('button', { name: 'Use template' }).first().click();
        await page.getByLabel('Create for').selectOption({ label: 'Athenemy Academy' });
        await page.getByLabel('Required for targeted members').check();
        await page.getByLabel('Enrol current members now').check();
        await page.getByLabel('Members', { exact: true }).check();
        await page.getByLabel('Due (days after enrolment)').fill('14');
        await page.getByRole('button', { name: 'Create draft course' }).click();
        await expect(page).toHaveURL(/\/dashboard\/courses\/[^/]+\/edit/);
        await expect(page.getByText(/member\(s\) enrolled/)).toBeVisible();
        const base = page.url().replace(/\/edit.*$/, '');

        await page.goto(`${base}/participants`);
        await expect(page.getByText(users.student.email).first()).toBeVisible();
        await expect(page.getByText(users.instructor.email)).toHaveCount(0);

        // Archive so repeated runs can adopt the template again.
        await page.goto(`${base}/edit`);
        page.once('dialog', (dialog) => dialog.accept());
        await page.getByRole('button', { name: 'Archive' }).click();
        await expect(page.getByRole('button', { name: /Restore as draft/ })).toBeVisible();
    });

    test('instructor manually enrols an existing learner', async ({ page }) => {
        const learner = await register(page, 'Manual Enrolee', `${unique('me')}@example.test`);
        await logout(page);
        await login(page, users.instructor);
        await page.goto('/dashboard/courses/learning-design-foundations/participants');
        await page.getByLabel('Email').fill(learner.email);
        await page.getByRole('button', { name: 'Enrol', exact: true }).click();
        await expect(page.getByText(learner.email).first()).toBeVisible();
    });

    test('students cannot reach course management', async ({ page }) => {
        await login(page, users.student);
        const res = await page.request.get('/dashboard/courses/create');
        expect(res.status()).toBe(403);
        await expect(page.getByRole('link', { name: 'Manage courses' })).toHaveCount(0);
    });
});
