import { expect, test } from '@playwright/test';

import { register, unique, users, login } from './helpers';

test.describe('catalogue and learning journeys', () => {
    test('guest browses, searches and filters the catalogue @mobile', async ({ page }) => {
        await page.goto('/courses');
        await expect(page.getByRole('link', { name: /Foundations of Learning Design/ })).toBeVisible();

        await page.getByLabel('Search').fill('web');
        await page.getByRole('button', { name: 'Search' }).click();
        await expect(page.getByRole('link', { name: /Writing for the Web/ })).toBeVisible();
        await expect(page.getByRole('link', { name: /Foundations of Learning Design/ })).toHaveCount(0);

        await page.getByRole('link', { name: 'Clear filters' }).click();
        await page.getByLabel('Price').selectOption('paid');
        await expect(page.getByRole('link', { name: /Data Literacy for Managers/ })).toBeVisible();
        await expect(page.getByRole('link', { name: /Writing for the Web/ })).toHaveCount(0);
    });

    test('guest previews a lesson and is asked to log in to enrol', async ({ page }) => {
        await page.goto('/courses/learning-design-foundations');
        await expect(page.getByRole('heading', { name: 'Foundations of Learning Design', level: 1 })).toBeVisible();
        await expect(page.getByRole('link', { name: 'Log in to enrol' })).toBeVisible();
        await page.goto('/learn/learning-design-foundations');
        await expect(page).toHaveURL(/\/login$/);
    });

    test('new learner enrols, studies every lesson, completes the course and gets a verifiable certificate', async ({
        page,
    }) => {
        test.setTimeout(120_000);
        await register(page, 'Casey Completer', `${unique('completer')}@example.test`);

        await page.goto('/courses/writing-for-the-web');
        await page.getByRole('button', { name: 'Enrol for free' }).click();
        await expect(page).toHaveURL(/\/learn\/writing-for-the-web/);

        await page.getByRole('link', { name: /Start course/ }).click();
        for (let i = 0; i < 10; i++) {
            await expect(page).toHaveURL(/\/lessons\//);
            await expect(page.getByRole('navigation', { name: 'Lesson navigation' })).toBeVisible();
            const complete = page.getByRole('button', { name: 'Mark lesson complete' });
            if (await complete.isVisible()) {
                await Promise.all([
                    page.waitForResponse((r) => r.url().includes('/completion') && r.request().method() === 'POST'),
                    complete.click(),
                ]);
                await expect(complete).toBeHidden();
                await page.waitForLoadState('networkidle');
            }
            const next = page
                .getByRole('navigation', { name: 'Lesson navigation' })
                .getByRole('link', { name: /Next/ });
            if ((await next.count()) === 0) break;
            const current = page.url();
            await next.click();
            await expect(page).not.toHaveURL(current);
        }

        await page.goto('/learn/writing-for-the-web');
        await expect(page.getByText('Course complete').first()).toBeVisible();
        await expect(page.getByText('Your certificate is ready').first()).toBeVisible();
        const number = (await page.locator('.font-mono').first().textContent())?.trim() ?? '';
        expect(number).toMatch(/^ATH-/);

        await page.getByRole('link', { name: 'View certificate' }).click();
        await expect(page.getByText('Casey Completer').first()).toBeVisible();
        const pdf = await page.request.get('/learn/writing-for-the-web/certificate/pdf');
        expect(pdf.status()).toBe(200);
        expect(pdf.headers()['content-type']).toContain('application/pdf');

        await page.goto('/certificates/verify');
        await page.getByLabel(/Certificate number/i).fill(number);
        await page.getByRole('button', { name: 'Verify' }).click();
        await expect(page.getByText('Writing for the Web').first()).toBeVisible();
        await expect(page.getByText(/Casey C\.?/).first()).toBeVisible();

        await page.goto('/dashboard/my-courses');
        await expect(page.getByText('Writing for the Web').first()).toBeVisible();
    });

    test('enrolment key gates a key-protected course', async ({ page }) => {
        await register(page, 'Key Holder', `${unique('key')}@example.test`);
        await page.goto('/courses/cohort-facilitation-lab');
        await page.getByLabel('Enrolment key').fill('WRONG');
        await page.getByRole('button', { name: 'Enrol for free' }).click();
        await expect(page.getByRole('alert').first()).toBeVisible();
        await page.getByLabel('Enrolment key').fill('FACILITATE');
        await page.getByRole('button', { name: 'Enrol for free' }).click();
        await expect(page).toHaveURL(/\/learn\/cohort-facilitation-lab/);
    });

    test('non-enrolled learner cannot open a non-preview lesson', async ({ page }) => {
        await register(page, 'Snooper', `${unique('snoop')}@example.test`);
        const res = await page.request.get('/learn/data-literacy-for-managers');
        expect([403, 404]).toContain(res.status());
    });

    test('seeded student resumes from the dashboard @mobile', async ({ page }) => {
        await login(page, users.student);
        await expect(page.getByRole('heading', { name: 'Continue learning' })).toBeVisible();
        await page
            .getByRole('link', { name: /Resume|Start/ })
            .first()
            .click();
        await expect(page).toHaveURL(/\/learn\//);
    });

    test('a learner with a non-Latin name gets a certificate PDF with embedded fonts', async ({ page }) => {
        test.setTimeout(120_000);
        const name = 'Zoë Łukasz 王小明';
        await register(page, name, `${unique('unicode')}@example.test`);

        await page.goto('/courses/writing-for-the-web');
        await page.getByRole('button', { name: 'Enrol for free' }).click();
        await expect(page).toHaveURL(/\/learn\/writing-for-the-web/);
        await page.getByRole('link', { name: /Start course/ }).click();
        for (let i = 0; i < 10; i++) {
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
            const next = page
                .getByRole('navigation', { name: 'Lesson navigation' })
                .getByRole('link', { name: /Next/ });
            if ((await next.count()) === 0) break;
            const current = page.url();
            await next.click();
            await expect(page).not.toHaveURL(current);
        }

        await page.goto('/learn/writing-for-the-web/certificate');
        await expect(page.getByText(name).first()).toBeVisible();
        const pdf = await page.request.get('/learn/writing-for-the-web/certificate/pdf');
        expect(pdf.status()).toBe(200);
        const body = (await pdf.body()).toString('latin1');
        expect(body.startsWith('%PDF')).toBe(true);
        expect(body.match(/FontFile2/g)?.length ?? 0).toBeGreaterThanOrEqual(2);
    });
});
