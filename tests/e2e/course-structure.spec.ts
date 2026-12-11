import { expect, type Page, test } from '@playwright/test';

import { login, logout, register, unique, users } from './helpers';

/** Creates a draft course with one section and returns its management base URL and slug. */
async function draftCourse(page: Page, title: string, section = 'Week 1') {
    await page.goto('/dashboard/courses/create');
    await page.getByLabel('Title', { exact: true }).fill(title);
    await page.getByLabel('Description').fill('Course built by the course structure suite.');
    await page.getByRole('button', { name: 'Create draft course' }).click();
    await expect(page).toHaveURL(/\/dashboard\/courses\/[^/]+\/(edit|curriculum)/);
    const base = page.url().replace(/\/(edit|curriculum).*$/, '');
    await page.goto(`${base}/curriculum`);
    await page.getByLabel('Title', { exact: true }).fill(section);
    await page.getByRole('button', { name: 'Add section' }).click();
    await expect(page.getByRole('region', { name: `Section ${section}` })).toBeVisible();
    return { base, slug: base.split('/').pop()! };
}

async function addLesson(page: Page, base: string, section: string, title: string, body = 'Lesson body.') {
    await page.goto(`${base}/curriculum`);
    await page.getByLabel(`New lesson in ${section}`).fill(title);
    await page
        .getByRole('region', { name: `Section ${section}` })
        .getByRole('button', { name: 'Lesson', exact: true })
        .click();
    await expect(page.getByLabel('Lesson title')).toHaveValue(title);
    await page.getByLabel('Lesson content (Markdown)').fill(body);
    await page.getByRole('button', { name: /Save lesson|Saved/ }).click();
    await expect(page.getByRole('button', { name: 'Saved' })).toBeVisible();
}

async function publish(page: Page, base: string) {
    await page.goto(`${base}/edit`);
    await page.getByRole('button', { name: 'Publish', exact: true }).click();
    await expect(page.getByText('Course published.')).toBeVisible();
}

/** Archives a course so suite runs don't crowd the seeded courses off the first catalogue page. */
async function archive(page: Page, base: string) {
    await page.goto(`${base}/edit`);
    page.once('dialog', (dialog) => dialog.accept());
    await page.getByRole('button', { name: 'Archive' }).click();
    await expect(page.getByRole('button', { name: /Restore as draft/ })).toBeVisible();
}

async function enrol(page: Page, slug: string) {
    await page.goto(`/courses/${slug}`);
    await page.getByRole('button', { name: 'Enrol for free' }).click();
    await expect(page).toHaveURL(new RegExp(`/learn/${slug}`));
}

test.describe('course structure engine', () => {
    test('activity chooser adds a page and link, and activities reorder across sections', async ({ page }) => {
        test.setTimeout(150_000);
        await login(page, users.instructor);
        const { base } = await draftCourse(page, `Structure ${unique('cs')}`);
        await addLesson(page, base, 'Week 1', 'Welcome');
        await page.goto(`${base}/curriculum`);
        await page.getByLabel('Title', { exact: true }).fill('Week 2');
        await page.getByRole('button', { name: 'Add section' }).click();
        await expect(page.getByRole('region', { name: 'Section Week 2' })).toBeVisible();

        await page.getByRole('button', { name: 'Add an activity to Week 1' }).click();
        const chooser = page.getByRole('dialog', { name: 'Add an activity' });
        await expect(chooser).toBeVisible();
        await chooser.getByLabel('Search activities').fill('link');
        await expect(chooser.getByRole('button', { name: /^Page/ })).toHaveCount(0);
        await chooser.getByRole('button', { name: /^Link/ }).click();
        await page.getByLabel('Title', { exact: true }).last().fill('Style guide');
        await page.getByLabel('Web address').fill('https://example.com/style');
        await page.getByRole('button', { name: 'Add link' }).click();
        await expect(page.getByText('Link added.')).toBeVisible();

        await page.getByRole('button', { name: 'Add an activity to Week 2' }).click();
        await page.getByRole('dialog').getByRole('button', { name: /^Page/ }).click();
        await page.getByLabel('Title', { exact: true }).last().fill('Reading notes');
        await page.getByLabel('Page content (Markdown)').fill('## Read this');
        await page.getByRole('button', { name: 'Add page' }).click();
        await expect(page.getByText('Page added.')).toBeVisible();
        await expect(page).toHaveURL(/\/activities\/\d+\/edit/);

        await page.goto(`${base}/curriculum`);
        const week1 = page.getByRole('list', { name: 'Activities in Week 1' });
        await expect(week1.getByRole('link', { name: 'Style guide', exact: true })).toBeVisible();
        await page.getByRole('button', { name: 'Move Style guide down' }).click();
        await page.getByRole('button', { name: 'Move Style guide down' }).click();
        await page.getByRole('button', { name: 'Save order' }).click();
        await expect(page.getByText('Outline order saved.')).toBeVisible();
        const week2 = page.getByRole('list', { name: 'Activities in Week 2' });
        await expect(week2.getByRole('link', { name: 'Style guide', exact: true })).toBeVisible();
        await expect(page.getByRole('list', { name: 'Activities in Week 1' }).getByText('Style guide')).toHaveCount(0);
    });

    test('a restricted lesson unlocks after the learner completes its prerequisite', async ({ page }) => {
        test.setTimeout(180_000);
        await login(page, users.instructor);
        const { base, slug } = await draftCourse(page, `Unlock ${unique('ul')}`);
        await addLesson(page, base, 'Week 1', 'Foundations');
        await addLesson(page, base, 'Week 1', 'Advanced topics', 'The advanced material.');

        await page.goto(`${base}/curriculum`);
        await page.getByRole('link', { name: 'Settings for Advanced topics' }).click();
        await page.getByLabel('Access restrictions: condition type to add').selectOption('completion');
        await page.getByLabel('Condition 1: activity').selectOption({ label: 'Foundations (Week 1)' });
        await page.getByRole('button', { name: 'Save settings' }).click();
        await expect(page.getByText('Activity settings saved.')).toBeVisible();
        await publish(page, base);
        await logout(page);

        await register(page, 'Restricted Learner', `${unique('rl')}@example.test`);
        await enrol(page, slug);
        const locked = page.getByText('Available after you complete Foundations');
        await expect(locked).toBeVisible();
        await expect(page.getByRole('link', { name: /Advanced topics/ })).toHaveCount(0);

        await page
            .getByRole('link', { name: /Foundations/ })
            .first()
            .click();
        const complete = page.getByRole('button', { name: 'Mark lesson complete' });
        await Promise.all([
            page.waitForResponse((r) => r.url().includes('/completion') && r.request().method() === 'POST'),
            complete.click(),
        ]);
        await expect(complete).toBeHidden();

        await page.goto(`/learn/${slug}`);
        await expect(locked).toHaveCount(0);
        await page.getByRole('link', { name: /Advanced topics/ }).click();
        await expect(page.getByText('The advanced material.')).toBeVisible();
        await logout(page);

        await login(page, users.instructor);
        await archive(page, base);
    });

    test('separate groups keep discussions apart', async ({ page }) => {
        test.setTimeout(180_000);
        await login(page, users.instructor);
        const { base, slug } = await draftCourse(page, `Groups ${unique('gr')}`);
        await addLesson(page, base, 'Week 1', 'Hello');
        await publish(page, base);
        await logout(page);

        const blue = await register(page, 'Blue Learner', `${unique('blue')}@example.test`);
        await enrol(page, slug);
        await logout(page);
        const red = await register(page, 'Red Learner', `${unique('red')}@example.test`);
        await enrol(page, slug);
        await logout(page);

        await login(page, users.instructor);
        await page.goto(`${base}/groups`);
        await page.getByLabel('Course group mode').selectOption('separate');
        await page.getByRole('button', { name: 'Save group mode' }).click();
        await expect(page.getByText('Group mode saved.')).toBeVisible();
        await page.getByLabel('email,group lines').fill(`email,group\n${blue.email},Blue\n${red.email},Red`);
        await page.getByRole('button', { name: 'Import' }).click();
        await expect(page.getByText('Imported 2 memberships.')).toBeVisible();
        await expect(page.getByRole('region', { name: 'Group Blue' }).getByText('Blue Learner')).toBeVisible();
        await logout(page);

        const topic = `Blue only ${unique('t')}`;
        await login(page, blue);
        await page.goto(`/learn/${slug}/discussions`);
        await page.getByLabel('Title', { exact: true }).fill(topic);
        await page.getByLabel('Message').first().fill('Plans for the blue group.');
        await page.getByRole('button', { name: 'Post thread' }).click();
        await expect(page.getByRole('heading', { name: topic })).toBeVisible();
        const threadUrl = page.url();
        await logout(page);

        await login(page, red);
        await page.goto(`/learn/${slug}/discussions`);
        await expect(page.getByText(topic)).toHaveCount(0);
        const direct = await page.request.get(threadUrl);
        expect(direct.status()).toBe(404);
        await logout(page);

        await login(page, users.instructor);
        await archive(page, base);
    });

    test('weekly courses show dated weeks and the completion report tracks learners', async ({ page }) => {
        test.setTimeout(180_000);
        await login(page, users.instructor);
        const title = `Weekly ${unique('wk')}`;
        const { base, slug } = await draftCourse(page, title, 'Orientation');
        await page.goto(`${base}/edit`);
        await page.getByLabel('Format').selectOption('weekly');
        await page.getByLabel('Start date').fill('2030-03-04');
        await page.getByRole('button', { name: 'Save settings' }).click();
        await expect(page.getByText('Course settings saved.')).toBeVisible();
        await addLesson(page, base, 'Orientation', 'Kick-off');
        await publish(page, base);
        await logout(page);

        const learner = await register(page, 'Weekly Learner', `${unique('wl')}@example.test`);
        await enrol(page, slug);
        await expect(page.getByRole('heading', { name: 'Weeks' })).toBeVisible();
        await expect(page.getByText(/4 Mar 2030|Mar 4, 2030/).first()).toBeVisible();
        await page
            .getByRole('link', { name: /Kick-off/ })
            .first()
            .click();
        const complete = page.getByRole('button', { name: 'Mark lesson complete' });
        await Promise.all([
            page.waitForResponse((r) => r.url().includes('/completion') && r.request().method() === 'POST'),
            complete.click(),
        ]);
        await expect(complete).toBeHidden();
        await logout(page);

        await login(page, users.instructor);
        await page.goto(`${base}/completion-report`);
        const report = page.getByRole('table', { name: 'Activity completion' });
        const row = report.getByRole('row').filter({ hasText: learner.email });
        await expect(row.getByLabel('Kick-off: complete')).toBeVisible();
        await expect(row.getByText('1/1')).toBeVisible();
        await archive(page, base);
    });
});
