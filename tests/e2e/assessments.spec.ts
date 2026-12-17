import { expect, test } from '@playwright/test';

import { login, logout, register, unique, users } from './helpers';

test.describe('assessment and gradebook journeys', () => {
    test('instructor builds a required quiz; a learner passes it, completes the course and sees grades', async ({
        page,
    }) => {
        test.setTimeout(180_000);
        const title = `Quiz Course ${unique('q')}`;

        // Instructor: course with one lesson + a required quiz.
        await login(page, users.instructor);
        await page.goto('/dashboard/courses/create');
        await page.getByLabel('Title', { exact: true }).fill(title);
        await page.getByLabel('Description').fill('Course used to verify quizzes and completion.');
        await page.getByRole('button', { name: 'Create draft course' }).click();
        await expect(page).toHaveURL(/\/dashboard\/courses\/[^/]+\/(edit|curriculum)/);
        const base = page.url().replace(/\/(edit|curriculum).*$/, '');

        await page.goto(`${base}/curriculum`);
        await page.getByLabel('Title', { exact: true }).fill('Only section');
        await page.getByRole('button', { name: 'Add section' }).click();
        await page.getByLabel('New lesson in Only section').fill('Read me');
        await page.getByRole('button', { name: 'Lesson' }).first().click();
        await expect(page.getByLabel('Lesson title')).toHaveValue('Read me');
        await page.getByLabel('Lesson content (Markdown)').fill('Short lesson body.');
        await page.getByRole('button', { name: /Save lesson|Saved/ }).click();
        await expect(page.getByRole('button', { name: 'Saved' })).toBeVisible();

        await page.goto(`${base}/assessments/create`);
        await page.getByLabel('Title', { exact: true }).fill('Final check');
        await page.getByLabel('Passing score (%)').fill('100');
        await page.getByLabel('Learners must pass this to complete the course').check();
        await page.getByRole('button', { name: 'Create assessment' }).click();
        await expect(page).toHaveURL(/\/assessments\/\d+/);

        const editor = page.getByRole('form', { name: 'New question' });
        await editor.getByLabel('Prompt').fill('Which colour is the Athenemy accent?');
        await editor.getByLabel('Option 1', { exact: true }).fill('Gold');
        await editor.getByLabel('Option 2', { exact: true }).fill('Purple');
        await editor.getByLabel('Option 1 is correct').check();
        await editor.getByRole('button', { name: 'Add question' }).click();
        await expect(page.getByText('Question added.')).toBeVisible();
        await expect(page.getByText('Which colour is the Athenemy accent?').first()).toBeVisible();
        const assessmentUrl = new URL(page.url()).pathname;

        await page.goto(`${base}/edit`);
        await page.getByRole('button', { name: 'Publish', exact: true }).click();
        await expect(page.getByText('Course published.')).toBeVisible();
        const slug = base.split('/').pop()!;
        await logout(page);

        // Learner: enrol, do the lesson, fail once, then pass.
        await register(page, 'Quiz Taker', `${unique('qt')}@example.test`);
        await page.goto(`/courses/${slug}`);
        await page.getByRole('button', { name: 'Enrol for free' }).click();
        await page.getByRole('link', { name: /Start course/ }).click();
        await page.getByRole('button', { name: 'Mark lesson complete' }).click();
        await expect(page.getByRole('button', { name: 'Mark lesson complete' })).toBeHidden();

        await page.goto(`/learn/${slug}`);
        await expect(page.getByText('Course complete')).toHaveCount(0);
        await page
            .getByRole('link', { name: /Final check/ })
            .first()
            .click();

        await page.getByRole('button', { name: /^Start/ }).click();
        await page.getByLabel('Purple').check();
        await page.getByRole('button', { name: 'Submit' }).click();
        await expect(page.getByText('Not passed').first()).toBeVisible();

        await page.goto(`/learn/${slug}`);
        await page
            .getByRole('link', { name: /Final check/ })
            .first()
            .click();
        await page.getByRole('button', { name: /Start new attempt/ }).click();
        await page.getByLabel('Gold').check();
        await page.getByRole('button', { name: 'Submit' }).click();
        await expect(page.getByText('Passed', { exact: true }).first()).toBeVisible();

        await page.goto(`/learn/${slug}`);
        await expect(page.getByText('Course complete').first()).toBeVisible();
        await expect(page.getByText('Your certificate is ready').first()).toBeVisible();

        await page.goto('/dashboard/grades');
        await expect(page.getByText(title).first()).toBeVisible();
        await logout(page);

        // Instructor: gradebook shows the learner; CSV export works.
        await login(page, users.instructor);
        await page.goto(`${base}/gradebook`);
        await expect(page.getByText('Quiz Taker').first()).toBeVisible();
        const csv = await page.request.get(`${base}/gradebook?format=csv`);
        expect([200]).toContain(csv.status());
        expect(assessmentUrl).toContain('/assessments/');
    });

    test('teacher previews stay out of the gradebook; linked banks draw live; categories weight the total', async ({
        page,
    }) => {
        test.setTimeout(120_000);
        const base = '/dashboard/courses/learning-design-foundations';

        // Instructor previews the seeded bank-linked quiz: the attempt draws 4 questions live.
        await login(page, users.instructor);
        await page.goto(`${base}/assessments`);
        await page.getByRole('link', { name: 'Foundations check' }).first().click();
        await page.getByRole('link', { name: 'Preview' }).click();
        await expect(page.getByRole('note').filter({ hasText: 'Preview mode' })).toBeVisible();
        await page
            .getByRole('button', { name: 'Start preview' })
            .or(page.getByRole('link', { name: 'Resume preview' }))
            .click();
        await expect(page.getByText('0 of 4 answered')).toBeVisible();
        await expect(page.getByRole('note').filter({ hasText: 'Preview mode' })).toBeVisible();
        page.once('dialog', (dialog) => void dialog.accept());
        await page.getByRole('button', { name: 'Submit' }).click();
        await expect(page).toHaveURL(/\/results\/\d+/);

        // Gradebook: only the seeded student, weighted 40/60 across Quizzes and Projects.
        await page.goto(`${base}/gradebook`);
        await expect(page.getByRole('columnheader', { name: /Quizzes/ })).toBeVisible();
        await expect(page.getByRole('columnheader', { name: /Projects/ })).toBeVisible();
        const rows = page.locator('tbody tr');
        await expect(rows.filter({ hasText: users.instructor.name })).toHaveCount(0);
        const student = rows.filter({ hasText: users.student.name });
        await expect(student).toHaveCount(1);
        // 100% quiz × 40% + 80% project × 60% = 88% → B.
        await expect(student.getByTestId('course-grade')).toHaveText('88%');
        await expect(student.getByTestId('course-letter')).toHaveText('B');

        const csv = await page.request.get(`${base}/gradebook/export`);
        expect(csv.status()).toBe(200);
        const text = await csv.text();
        const header = text.split('\r\n')[0];
        expect(header).toContain('Quizzes (40%),Projects (60%),');
        expect(header).toMatch(/,Course grade %,Letter$/);
        expect(text).not.toContain(users.instructor.email);
    });

    test('non-enrolled learners cannot open an assessment', async ({ page }) => {
        await login(page, users.student);
        const res = await page.request.get('/learn/data-literacy-for-managers/assessments/1');
        expect([403, 404]).toContain(res.status());
    });
});
