import { expect, test, type Page } from '@playwright/test';

import { login, logout, register, unique, users } from './helpers';

/** A one-page PDF with real text, small enough to build inline. */
function essayPdf(): Buffer {
    const stream = 'BT /F1 24 Tf 72 700 Td (Essay draft for marking) Tj ET';
    const objects = [
        '<</Type/Catalog/Pages 2 0 R>>',
        '<</Type/Pages/Kids[3 0 R]/Count 1/MediaBox[0 0 612 792]>>',
        '<</Type/Page/Parent 2 0 R/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>>>',
        `<</Length ${stream.length}>>stream\n${stream}\nendstream`,
        '<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>',
    ];
    let body = '%PDF-1.4\n';
    const offsets: number[] = [];
    objects.forEach((object, index) => {
        offsets.push(body.length);
        body += `${index + 1} 0 obj${object}endobj\n`;
    });
    const xref = body.length;
    body += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
    body += offsets.map((offset) => `${String(offset).padStart(10, '0')} 00000 n \n`).join('');
    body += `trailer<</Size ${objects.length + 1}/Root 1 0 R>>\nstartxref\n${xref}\n%%EOF\n`;
    return Buffer.from(body, 'latin1');
}

/** Instructor creates and publishes a one-lesson course; returns its manage base path and slug. */
async function publishedCourse(page: Page, title: string) {
    await login(page, users.instructor);
    await page.goto('/dashboard/courses/create');
    await page.getByLabel('Title', { exact: true }).fill(title);
    await page.getByLabel('Description').fill('Course used to verify marking and gradebook depth.');
    await page.getByRole('button', { name: 'Create draft course' }).click();
    await expect(page).toHaveURL(/\/dashboard\/courses\/[^/]+\/(edit|curriculum)/);
    const base = new URL(page.url()).pathname.replace(/\/(edit|curriculum).*$/, '');

    await page.goto(`${base}/curriculum`);
    await page.getByLabel('Title', { exact: true }).fill('Only section');
    await page.getByRole('button', { name: 'Add section' }).click();
    await page.getByLabel('New lesson in Only section').fill('Read me');
    await page.getByRole('button', { name: 'Lesson' }).first().click();
    await expect(page.getByLabel('Lesson title')).toHaveValue('Read me');
    await page.getByLabel('Lesson content (Markdown)').fill('Short lesson body.');
    await page.getByRole('button', { name: /Save lesson|Saved/ }).click();
    await expect(page.getByRole('button', { name: 'Saved' })).toBeVisible();

    await page.goto(`${base}/edit`);
    await page.getByRole('button', { name: 'Publish', exact: true }).click();
    await expect(page.getByText('Course published.')).toBeVisible();
    return { base, slug: base.split('/').pop()! };
}

async function createAssessment(page: Page, base: string, title: string, setup?: (page: Page) => Promise<void>) {
    await page.goto(`${base}/assessments/create`);
    await page.getByLabel('Title', { exact: true }).fill(title);
    await setup?.(page);
    await page.getByRole('button', { name: 'Create assessment' }).click();
    await expect(page).toHaveURL(/\/assessments\/\d+$/);
}

async function enrolNewLearner(page: Page, slug: string, name: string) {
    const learner = await register(page, name, `${unique('m4')}@example.test`);
    await page.goto(`/courses/${slug}`);
    await page.getByRole('button', { name: 'Enrol for free' }).click();
    await expect(page.getByRole('link', { name: /Start course|Continue/ }).first()).toBeVisible();
    return learner;
}

async function openAssessment(page: Page, slug: string, title: string) {
    await page.goto(`/learn/${slug}`);
    await page
        .getByRole('link', { name: new RegExp(title) })
        .first()
        .click();
    await page.getByRole('button', { name: /^Start/ }).click();
}

test.describe('assignment marking workflow, quiz depth and scales', () => {
    test('learner submits a PDF; marker annotates and grades; moderator releases; learner sees annotated feedback', async ({
        page,
    }) => {
        test.setTimeout(240_000);
        const pageErrors: Error[] = [];
        page.on('pageerror', (error) => pageErrors.push(error));
        const { base, slug } = await publishedCourse(page, `Marking ${unique('mk')}`);
        await createAssessment(page, base, 'Reflective essay', async (form) => {
            await form.getByLabel('Type', { exact: true }).selectOption('assignment');
            await form.getByLabel('Use a marking workflow: marks stay hidden until released').check();
            await form.getByLabel('Submission statement').fill('This is my own work.');
        });
        await logout(page);

        // Learner hands in a PDF after confirming the statement.
        const learner = await enrolNewLearner(page, slug, 'Essay Writer');
        await openAssessment(page, slug, 'Reflective essay');
        await page.getByLabel('Response').fill('My essay is attached.');
        await page
            .locator('#files')
            .setInputFiles({ name: 'essay.pdf', mimeType: 'application/pdf', buffer: essayPdf() });
        await expect(page.getByRole('button', { name: 'Submit' })).toBeDisabled();
        await page.getByLabel('This is my own work.').check();
        await page.getByRole('button', { name: 'Submit' }).click();
        await expect(page).toHaveURL(/\/results\/\d+/);
        await expect(page.getByText(/once they're released/)).toBeVisible();
        const resultUrl = page.url();
        await logout(page);

        // Marker annotates page 1, then marks it ready for release (hidden from the learner).
        await login(page, users.instructor);
        await page.goto(`${base}/grading`);
        await page
            .getByRole('row', { name: /Essay Writer/ })
            .getByRole('link', { name: 'Grade' })
            .click();
        const layer = page.getByTestId('annotation-layer-1');
        await expect(layer).toBeVisible({ timeout: 30_000 });
        await layer.click({ position: { x: 120, y: 90 } });
        const comment = page.getByLabel('Comment 1 on page 1');
        await comment.fill('Strong opening paragraph.');
        await comment.blur();
        await expect(page.getByText('Saved page 1')).toBeVisible();
        await page.getByRole('button', { name: 'Highlight' }).click();
        await layer.hover({ position: { x: 60, y: 140 } });
        await page.mouse.down();
        await layer.hover({ position: { x: 360, y: 170 } });
        await page.mouse.up();

        await page.getByLabel('Score (%)').fill('85');
        await page.getByLabel('Feedback', { exact: true }).fill('Well argued; tighten the conclusion.');
        await page.getByLabel('Workflow state').selectOption('ready_for_release');
        await page.getByRole('button', { name: 'Save grade' }).click();
        await expect(page.getByText(/Learners will see it once it's released/)).toBeVisible();
        await logout(page);

        // Still hidden from the learner.
        await login(page, learner);
        await page.goto(resultUrl);
        await expect(page.getByTestId('result-score')).toHaveCount(0);
        await expect(page.getByText('Well argued')).toHaveCount(0);
        await logout(page);

        // Moderator (site admin) releases in bulk from the queue.
        await login(page, users.admin);
        await page.goto(`${base}/grading?state=ready_for_release`);
        await page.getByLabel('Select Essay Writer').check();
        await page.getByLabel('Bulk action', { exact: true }).selectOption('release');
        await page.getByRole('button', { name: 'Apply' }).click();
        await expect(page.getByText('Updated 1 submission(s).')).toBeVisible();
        await logout(page);

        // Learner now sees the mark, written feedback and the annotated PDF.
        await login(page, learner);
        await page.goto(resultUrl);
        await expect(page.getByTestId('result-score')).toHaveText('85%');
        await expect(page.getByText('Well argued; tighten the conclusion.')).toBeVisible();
        await expect(page.getByText('Annotated feedback on essay.pdf')).toBeVisible();
        await expect(page.getByText('Strong opening paragraph.')).toBeVisible();
        const href = await page.getByRole('link', { name: 'Download annotated PDF' }).getAttribute('href');
        const pdf = await page.request.get(href!);
        expect(pdf.status()).toBe(200);
        expect(pdf.headers()['content-type']).toContain('application/pdf');
        expect((await pdf.body()).subarray(0, 5).toString()).toBe('%PDF-');

        // Navigating away unmounts the read-only PdfAnnotator without crashing.
        await page.getByRole('link', { name: 'Back to Reflective essay' }).click();
        await expect(page).toHaveURL(/\/assessments\/\d+$/);
        expect(pageErrors).toEqual([]);
    });

    test('quiz with matching and numerical questions grades automatically', async ({ page }) => {
        test.setTimeout(180_000);
        const { base, slug } = await publishedCourse(page, `Quiz depth ${unique('qd')}`);
        await createAssessment(page, base, 'Capitals and units');

        const editor = page.getByRole('form', { name: 'New question' });
        await editor.getByLabel('Question type').selectOption('matching');
        await editor.getByLabel('Prompt').fill('Match each country to its capital');
        await editor.getByLabel('Item 1', { exact: true }).fill('France');
        await editor.getByLabel('Match 1', { exact: true }).fill('Paris');
        await editor.getByLabel('Item 2', { exact: true }).fill('Japan');
        await editor.getByLabel('Match 2', { exact: true }).fill('Tokyo');
        await editor.getByRole('button', { name: 'Add question' }).click();
        await expect(page.getByText('France → Paris')).toBeVisible();

        await editor.getByLabel('Question type').selectOption('numerical');
        await editor.getByLabel('Prompt').fill('How long is the rod?');
        await editor.getByLabel('Answer', { exact: true }).fill('2.5');
        await editor.getByLabel('Accept within ±').fill('0.05');
        await editor.getByRole('button', { name: 'Add unit' }).click();
        await editor.getByLabel('Unit 1', { exact: true }).fill('m');
        await editor.getByRole('button', { name: 'Add unit' }).click();
        await editor.getByLabel('Unit 2', { exact: true }).fill('cm');
        await editor.getByLabel('Unit 2 multiplier').fill('100');
        await editor.getByRole('button', { name: 'Add question' }).click();
        await expect(page.getByText(/Answer: 2\.5 ± 0\.05/)).toBeVisible();
        await logout(page);

        await enrolNewLearner(page, slug, 'Quiz Learner');
        await openAssessment(page, slug, 'Capitals and units');
        await page.getByLabel('Match for France').selectOption({ label: 'Paris' });
        await page.getByLabel('Match for Japan').selectOption({ label: 'Tokyo' });
        await page.getByLabel('Your answer').fill('251 cm');
        await page.getByRole('button', { name: 'Submit' }).click();
        await expect(page).toHaveURL(/\/results\/\d+/);
        await expect(page.getByTestId('result-score')).toHaveText('100%');
        await expect(page.getByText('Passed', { exact: true }).first()).toBeVisible();
    });

    test('scale-graded assignment shows its scale label in the gradebook', async ({ page }) => {
        test.setTimeout(180_000);
        const { base, slug } = await publishedCourse(page, `Scales ${unique('sc')}`);
        await page.goto(`${base}/grade-scales`);
        const scaleForm = page.getByRole('form', { name: 'New scale' });
        await scaleForm.getByLabel('Scale name').fill('Competency');
        await scaleForm.getByRole('button', { name: 'Create scale' }).click();
        await expect(page.getByText('Not yet → Achieved → Excellent')).toBeVisible();

        await createAssessment(page, base, 'Studio portfolio', async (form) => {
            await form.getByLabel('Type', { exact: true }).selectOption('assignment');
            await form
                .getByLabel('Grade with a scale')
                .selectOption({ label: 'Competency (Not yet / Achieved / Excellent)' });
        });
        await logout(page);

        const learner = await enrolNewLearner(page, slug, 'Scale Learner');
        await openAssessment(page, slug, 'Studio portfolio');
        await page.getByLabel('Response').fill('Portfolio link and reflection.');
        await page.getByRole('button', { name: 'Submit' }).click();
        await expect(page).toHaveURL(/\/results\/\d+/);
        await logout(page);

        await login(page, users.instructor);
        await page.goto(`${base}/grading`);
        await page
            .getByRole('row', { name: /Scale Learner/ })
            .getByRole('link', { name: 'Grade' })
            .click();
        await page.getByLabel('Grade', { exact: true }).selectOption({ label: 'Excellent' });
        await page.getByRole('button', { name: 'Save grade' }).click();
        await expect(page.getByText('Grade saved.')).toBeVisible();

        await page.goto(`${base}/gradebook`);
        const row = page.locator('tbody tr').filter({ hasText: 'Scale Learner' });
        await expect(row.getByText('Excellent')).toBeVisible();
        await expect(row.getByTestId('course-grade')).toHaveText('100%');
        const xlsx = await page.request.get(`${base}/gradebook/export.xlsx`);
        expect(xlsx.status()).toBe(200);
        await logout(page);

        await login(page, learner);
        await page.goto(`/dashboard/grades/${slug}`);
        await expect(page.getByText('Excellent').first()).toBeVisible();
    });
});
