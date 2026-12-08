import { type Browser, expect, type Page, test } from '@playwright/test';

import { login, register, unique, users } from './helpers';

/** A published course with one section; returns its management base URL and slug. */
async function publishedCourse(page: Page, title: string, lesson?: { title: string; body: string }) {
    await page.goto('/dashboard/courses/create');
    await page.getByLabel('Title', { exact: true }).fill(title);
    await page.getByLabel('Description').fill('Course built by the collaboration suite.');
    await page.getByRole('button', { name: 'Create draft course' }).click();
    await expect(page).toHaveURL(/\/dashboard\/courses\/[^/]+\/(edit|curriculum)/);
    const base = page.url().replace(/\/(edit|curriculum).*$/, '');
    await page.goto(`${base}/curriculum`);
    await page.getByLabel('Title', { exact: true }).fill('Week 1');
    await page.getByRole('button', { name: 'Add section' }).click();
    await expect(page.getByRole('region', { name: 'Section Week 1' })).toBeVisible();

    const lessonTitle = lesson?.title ?? 'Welcome';
    await page.getByLabel('New lesson in Week 1').fill(lessonTitle);
    await page
        .getByRole('region', { name: 'Section Week 1' })
        .getByRole('button', { name: 'Lesson', exact: true })
        .click();
    await expect(page.getByLabel('Lesson title')).toHaveValue(lessonTitle);
    await page.getByLabel('Lesson content (Markdown)').fill(lesson?.body ?? 'Hello.');
    await page.getByRole('button', { name: /Save lesson|Saved/ }).click();
    await expect(page.getByRole('button', { name: 'Saved' })).toBeVisible();

    await page.goto(`${base}/edit`);
    await page.getByRole('button', { name: 'Publish', exact: true }).click();
    await expect(page.getByText('Course published.')).toBeVisible();
    return { base, slug: base.split('/').pop()! };
}

/** Opens an activity as course staff, via the setup screen's learner view link. */
async function openAsTeacher(page: Page, setup: string, title: string) {
    await page.goto(setup);
    const href = await page.getByRole('link', { name: /View as learner/ }).getAttribute('href');
    await page.goto(href!);
    await expect(page.getByRole('heading', { level: 1, name: title })).toBeVisible();
}

/** Adds a collaborative activity through the activity chooser and its create screen. */
async function addActivity(page: Page, base: string, label: RegExp, title: string) {
    await page.goto(`${base}/curriculum`);
    await page.getByRole('button', { name: 'Add an activity to Week 1' }).click();
    await page.getByRole('dialog').getByRole('button', { name: label }).click();
    await page.getByRole('link', { name: /editor/ }).click();
    await expect(page.getByRole('heading', { name: 'Add a collaborative activity' })).toBeVisible();
    await page.getByLabel('Title', { exact: true }).fill(title);
    await page.getByRole('button', { name: 'Create activity' }).click();
    await expect(page.getByText('Activity added. Finish setting it up below.')).toBeVisible();
    return page.url();
}

async function archive(page: Page, base: string) {
    await page.goto(`${base}/edit`);
    page.once('dialog', (dialog) => dialog.accept());
    await page.getByRole('button', { name: 'Archive' }).click();
    await expect(page.getByRole('button', { name: /Restore as draft/ })).toBeVisible();
}

async function learnerSession(browser: Browser, slug: string, name: string) {
    const context = await browser.newContext();
    const page = await context.newPage();
    await register(page, name, `${unique('m3')}@example.test`);
    await page.goto(`/courses/${slug}`);
    await page.getByRole('button', { name: 'Enrol for free' }).click();
    await expect(page).toHaveURL(new RegExp(`/learn/${slug}`));
    return { context, page };
}

async function openActivity(page: Page, slug: string, title: string) {
    await page.goto(`/learn/${slug}`);
    await page
        .getByRole('link', { name: new RegExp(title) })
        .first()
        .click();
    await expect(page.getByRole('heading', { level: 1, name: title })).toBeVisible();
}

test.describe('collaborative activities', () => {
    test('workshop: three learners submit, peer-assess and receive both grades', async ({ page, browser }) => {
        test.setTimeout(300_000);
        await login(page, users.instructor);
        const { base, slug } = await publishedCourse(page, `Workshop ${unique('ws')}`);
        const setup = await addActivity(page, base, /Workshop/, 'Outcome review');
        await page.getByLabel('Criterion').fill('Outcomes are measurable');
        await page.getByRole('button', { name: 'Add criterion' }).click();
        await expect(page.getByText('Criterion added.')).toBeVisible();
        await page.getByLabel('Submission', { exact: true }).check();
        await page.getByRole('button', { name: 'Switch phase' }).click();
        await expect(page.getByText('Workshop moved to submission.')).toBeVisible();

        const learners = [];
        for (const name of ['Ana Peer', 'Ben Peer', 'Cy Peer']) {
            const session = await learnerSession(browser, slug, name);
            await openActivity(session.page, slug, 'Outcome review');
            await session.page.getByLabel('Title', { exact: true }).fill(`${name}'s outcomes`);
            await session.page.getByLabel('Your work').fill('Learners can design a rubric.');
            await session.page.getByRole('button', { name: 'Submit' }).click();
            await expect(session.page.getByText('Submission saved.')).toBeVisible();
            learners.push(session);
        }

        await page.goto(setup);
        await page.getByLabel('Assessment', { exact: true }).check();
        await page.getByRole('button', { name: 'Switch phase' }).click();
        await expect(page.getByText('Workshop moved to assessment.')).toBeVisible();
        await page.getByRole('button', { name: 'Allocate reviewers' }).click();
        await expect(page.getByText('6 reviews allocated.')).toBeVisible();

        for (const { page: learner } of learners) {
            for (let review = 0; review < 2; review++) {
                await openActivity(learner, slug, 'Outcome review');
                await learner
                    .getByRole('listitem')
                    .filter({ hasText: 'To do' })
                    .getByRole('link', { name: /^Assess/ })
                    .first()
                    .click();
                await learner.getByLabel('Score (out of 10)').fill('8');
                await learner.getByLabel('Overall feedback').fill('Clear and measurable.');
                await learner.getByRole('button', { name: 'Save assessment' }).click();
                await expect(learner.getByText('Assessment saved.')).toBeVisible();
            }
            await expect(learner.getByText('Assessed', { exact: true })).toHaveCount(2);
        }

        await page.goto(setup);
        await page.getByLabel('Grading evaluation', { exact: true }).check();
        await page.getByRole('button', { name: 'Switch phase' }).click();
        await expect(page.getByText('Workshop moved to grading evaluation.')).toBeVisible();

        const first = learners[0].page;
        await openActivity(first, slug, 'Outcome review');
        await expect(first.getByText('Grade for your submission')).toBeVisible();
        const grades = first.getByRole('region', { name: 'Your grades' });
        await expect(grades.getByText('80%', { exact: true })).toBeVisible();
        await expect(grades.getByText('100%', { exact: true })).toBeVisible();
        await expect(first.getByText('Clear and measurable.').first()).toBeVisible();

        for (const { context } of learners) await context.close();
        await archive(page, base);
    });

    test('glossary entries auto-link into lessons', async ({ page, browser }) => {
        test.setTimeout(180_000);
        await login(page, users.instructor);
        const { base, slug } = await publishedCourse(page, `Glossary ${unique('gl')}`, {
            title: 'Assessing work',
            body: 'Every assignment deserves a clear rubric.',
        });
        const glossarySetup = await addActivity(page, base, /Glossary/, 'Key terms');
        await page.getByLabel('Link terms automatically in lessons and pages').check();
        await page.getByRole('button', { name: 'Save settings' }).click();
        await expect(page.getByText('Settings saved.')).toBeVisible();

        const learner = await learnerSession(browser, slug, 'Gil Learner');
        await openActivity(learner.page, slug, 'Key terms');
        await learner.page.getByRole('textbox', { name: 'Term', exact: true }).fill('Rubric');
        await learner.page
            .getByRole('textbox', { name: 'Definition', exact: true })
            .fill('A scoring guide with levels.');
        await learner.page.getByRole('button', { name: 'Add entry' }).click();
        await expect(learner.page.getByText('It appears to others once a teacher approves it.')).toBeVisible();

        await openAsTeacher(page, glossarySetup, 'Key terms');
        await page.getByRole('button', { name: 'Approve Rubric' }).click();
        await expect(page.getByText('Entry approved.')).toBeVisible();

        await learner.page.goto(`/learn/${slug}`);
        await learner.page
            .getByRole('link', { name: /Assessing work/ })
            .first()
            .click();
        const link = learner.page.locator('a.glossary-link', { hasText: 'rubric' });
        await expect(link).toBeVisible();
        await link.click();
        await expect(learner.page.getByText('A scoring guide with levels.')).toBeVisible();

        await learner.context.close();
        await archive(page, base);
    });

    test('wiki pages are edited and an old version restored', async ({ page, browser }) => {
        test.setTimeout(180_000);
        await login(page, users.instructor);
        const { base, slug } = await publishedCourse(page, `Wiki ${unique('wk')}`);
        await addActivity(page, base, /Wiki/, 'Team handbook');

        const { context, page: learner } = await learnerSession(browser, slug, 'Wren Writer');
        await openActivity(learner, slug, 'Team handbook');
        await learner.getByRole('link', { name: 'Create this page' }).click();
        await learner.getByLabel('Page content').fill('First draft. See [[Meeting notes]].');
        await learner.getByRole('button', { name: 'Save page' }).click();
        await expect(learner.getByText('Page saved.')).toBeVisible();
        await expect(learner.getByRole('link', { name: 'Meeting notes (new page)' })).toBeVisible();

        await learner.getByRole('link', { name: 'Edit' }).click();
        await learner.getByLabel('Page content').fill('Second draft replaces everything.');
        await learner.getByRole('button', { name: 'Save page' }).click();
        await expect(learner.getByText('Second draft replaces everything.')).toBeVisible();

        await learner.getByRole('link', { name: 'History' }).click();
        await expect(learner.getByText('Changes from version 1 to 2')).toBeVisible();
        learner.once('dialog', (dialog) => dialog.accept());
        await learner.getByRole('button', { name: 'Restore Version 1' }).click();
        await expect(learner.getByText('Version 1 restored.')).toBeVisible();
        await expect(learner.getByText('First draft.')).toBeVisible();

        await context.close();
        await archive(page, base);
    });

    test('choice results and feedback submissions with charted results', async ({ page, browser }) => {
        test.setTimeout(180_000);
        await login(page, users.instructor);
        const { base, slug } = await publishedCourse(page, `Polls ${unique('pl')}`);
        const choiceSetup = await addActivity(page, base, /Choice/, 'Best session time');
        for (const option of ['Morning', 'Evening']) {
            await page.getByLabel('Option', { exact: true }).fill(option);
            await page.getByRole('button', { name: 'Add option' }).click();
            await expect(page.getByText('Option added.')).toBeVisible();
        }
        await page.goto(choiceSetup);
        const feedbackSetup = await addActivity(page, base, /Feedback/, 'Course survey');
        await page.getByLabel('Question', { exact: true }).fill('Was this useful?');
        await page.getByLabel('Options (one per line)').fill('Yes\nNo');
        await page.getByRole('button', { name: 'Add question' }).click();
        await expect(page.getByText('Question added.')).toBeVisible();

        const { context, page: learner } = await learnerSession(browser, slug, 'Cho Voter');
        await openActivity(learner, slug, 'Best session time');
        await expect(learner.getByText('Results appear once you answer.')).toBeVisible();
        await learner.getByLabel('Evening').check();
        await learner.getByRole('button', { name: 'Save answer' }).click();
        await expect(learner.getByText('Answer saved.')).toBeVisible();
        await expect(learner.getByRole('img', { name: 'Best session time' })).toBeVisible();
        await expect(learner.getByText('1 in total')).toBeVisible();

        await openActivity(learner, slug, 'Course survey');
        await learner.getByLabel('Yes').check();
        await learner.getByRole('button', { name: 'Submit response' }).click();
        await expect(learner.getByText('Thanks — your response was recorded.').first()).toBeVisible();

        await openAsTeacher(page, feedbackSetup, 'Course survey');
        await expect(page.getByText('Results (1 responses)')).toBeVisible();
        await expect(page.getByRole('img', { name: 'Was this useful?' })).toBeVisible();
        await expect(page.getByRole('link', { name: 'CSV' })).toBeVisible();

        await context.close();
        await archive(page, base);
    });

    test('database entries can be added and searched', async ({ page, browser }) => {
        test.setTimeout(180_000);
        await login(page, users.instructor);
        const { base, slug } = await publishedCourse(page, `Database ${unique('db')}`);
        await addActivity(page, base, /Database/, 'Idea bank');
        await page.getByLabel('Field name').fill('Idea');
        await page.getByRole('checkbox', { name: 'Required' }).check();
        await page.getByRole('button', { name: 'Add field' }).click();
        await expect(page.getByText('Field added.')).toBeVisible();

        const { context, page: learner } = await learnerSession(browser, slug, 'Dee Base');
        await openActivity(learner, slug, 'Idea bank');
        for (const idea of ['Role-play the help desk', 'Escape room review']) {
            await learner.getByLabel('Idea *').fill(idea);
            await learner.getByRole('button', { name: 'Add entry' }).click();
            await expect(learner.getByRole('cell', { name: idea })).toBeVisible();
        }
        await learner.getByPlaceholder('Search entries').fill('escape');
        await learner.getByRole('button', { name: 'Search' }).click();
        await expect(learner.getByRole('cell', { name: 'Escape room review' })).toBeVisible();
        await expect(learner.getByRole('cell', { name: 'Role-play the help desk' })).toHaveCount(0);

        await context.close();
        await archive(page, base);
    });

    test('H5P packages upload, launch and record a score', async ({ page, browser }) => {
        test.setTimeout(180_000);
        await login(page, users.instructor);
        const { base, slug } = await publishedCourse(page, `H5P ${unique('hp')}`);
        await addActivity(page, base, /H5P/, 'Interactive check');
        await page.getByLabel('Upload package (.h5p)').setInputFiles('database/fixtures/h5p/quick-check.h5p');
        await page.getByRole('button', { name: 'Upload', exact: true }).click();
        await expect(page.getByText('H5P package uploaded.')).toBeVisible();
        await expect(page.getByText('H5P.AthenemyCheck')).toBeVisible();

        const { context, page: learner } = await learnerSession(browser, slug, 'Hal Player');
        await openActivity(learner, slug, 'Interactive check');
        await learner.getByRole('button', { name: 'Start' }).click();
        const player = learner.frameLocator('iframe[title="Interactive check"]');
        await player.getByText('four-level rubric').click();
        await player.getByRole('button', { name: 'Check answer' }).click();
        await expect(player.getByText('Correct!')).toBeVisible();
        await expect(learner.getByText('Best score 100%')).toBeVisible();

        await context.close();
        await archive(page, base);
    });
});

test('seeded collaborative activities have no serious accessibility violations', async ({ page }) => {
    test.setTimeout(180_000);
    const { default: AxeBuilder } = await import('@axe-core/playwright');
    await login(page, users.student);
    await page.goto('/learn/learning-design-foundations');
    const section = page.getByText('Work together').first();
    await expect(section).toBeVisible();
    const hrefs = await page
        .locator(
            'a[href*="/workshops/"], a[href*="/glossaries/"], a[href*="/wikis/"], a[href*="/choices/"], a[href*="/feedback/"], a[href*="/databases/"], a[href*="/h5p/"]',
        )
        .evaluateAll((links) => [...new Set(links.map((link) => link.getAttribute('href')!))]);
    expect(hrefs.length).toBeGreaterThanOrEqual(7);
    for (const href of hrefs) {
        await page.goto(href);
        await page.waitForLoadState('networkidle');
        const results = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']).analyze();
        const blocking = results.violations.filter((v) => v.impact === 'critical' || v.impact === 'serious');
        expect(blocking.map((v) => `${href}: ${v.id} ${v.nodes.map((n) => n.target.join(' ')).join(', ')}`)).toEqual(
            [],
        );
    }
});
