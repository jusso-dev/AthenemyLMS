import { expect, test } from '@playwright/test';

import { firstLink, latestMailTo, login, logout, register, unique, users } from './helpers';

test.describe('organisation, portal and admin journeys', () => {
    test('a new user creates an organisation, invites a colleague by email, and the colleague accepts', async ({
        page,
    }) => {
        test.setTimeout(120_000);
        await register(page, 'Olive Owner', `${unique('owner')}@example.test`);
        await page.goto('/onboarding/organization');
        const orgName = `Org ${unique('o')}`;
        await page.getByLabel('Organisation name').fill(orgName);
        await page.getByRole('button', { name: 'Create organisation' }).click();
        await expect(page).toHaveURL(/\/dashboard/);
        await expect(
            page
                .getByRole('navigation', { name: 'Dashboard' })
                .getByRole('link', { name: 'Organisation', exact: true }),
        ).toBeVisible();

        await page.goto('/dashboard/organization/invitations');
        const inviteeEmail = `${unique('invitee')}@example.test`;
        await page.getByLabel('Email').fill(inviteeEmail);
        await page.getByRole('button', { name: 'Send invitation' }).click();
        await expect(page.getByText(inviteeEmail).first()).toBeVisible();
        await logout(page);

        const mail = await latestMailTo(inviteeEmail, /invited to join/);
        const link = firstLink(mail.Text, /https?:\/\/\S+\/invitations\/[A-Za-z0-9_-]+/);
        const path = new URL(link).pathname;

        await page.goto(path);
        await expect(page.getByRole('link', { name: 'Create account' })).toBeVisible();
        await register(page, 'Ivan Invitee', inviteeEmail);
        await page.goto('/dashboard/my-courses');
        await expect(page.getByRole('navigation', { name: 'Dashboard' })).toBeVisible();
        await logout(page);

        await login(page, { email: users.admin.email, password: users.admin.password });
        await page.goto('/dashboard/admin/users?search=' + encodeURIComponent(inviteeEmail));
        await expect(page.getByText(inviteeEmail).first()).toBeVisible();
    });

    test('existing user accepts an invitation through the link', async ({ page }) => {
        const invitee = await register(page, 'Link Accepter', `${unique('acc')}@example.test`);
        await logout(page);

        await login(page, users.admin);
        await page.goto('/dashboard/organization/invitations');
        await page.getByLabel('Email').fill(invitee.email);
        await page.getByRole('button', { name: 'Send invitation' }).click();
        await expect(page.getByText(invitee.email).first()).toBeVisible();
        await logout(page);

        const mail = await latestMailTo(invitee.email, /invited to join/);
        const path = new URL(firstLink(mail.Text, /https?:\/\/\S+\/invitations\/[A-Za-z0-9_-]+/)).pathname;
        await login(page, invitee);
        await page.goto(path);
        await page.getByRole('button', { name: /Accept and join/ }).click();
        await expect(page).toHaveURL(/\/dashboard/);
    });

    test('public branded portal shows published content @mobile', async ({ page }) => {
        await page.goto('/s/academy');
        await expect(page.getByRole('heading').first()).toBeVisible();
        const res = await page.request.get('/s/does-not-exist');
        expect(res.status()).toBe(404);
        const embed = await page.request.get('/embed/academy/courses');
        expect(embed.status()).toBe(200);
    });

    test('site admin suspends and unsuspends a user, blocking their login', async ({ page }) => {
        const victim = await register(page, 'Suspend Me', `${unique('sus')}@example.test`);
        await logout(page);

        await login(page, users.admin);
        await page.goto('/dashboard/admin/users?search=' + encodeURIComponent(victim.email));
        page.once('dialog', (d) => d.accept());
        await page.getByRole('button', { name: 'Suspend', exact: true }).click();
        await expect(page.getByRole('button', { name: 'Unsuspend' })).toBeVisible();
        await logout(page);

        await page.goto('/login');
        await page.getByLabel('Email').fill(victim.email);
        await page.getByLabel('Password').fill(victim.password);
        await page.getByRole('button', { name: 'Log in' }).click();
        await expect(page.getByText(/suspended/i)).toBeVisible();

        await login(page, users.admin);
        await page.goto('/dashboard/admin/users?search=' + encodeURIComponent(victim.email));
        await page.getByRole('button', { name: 'Unsuspend' }).click();
        await expect(page.getByRole('button', { name: 'Suspend', exact: true })).toBeVisible();
        await logout(page);
        await login(page, victim);
    });

    test('a user changes their password in settings', async ({ page }) => {
        const account = await register(page, 'Pass Changer', `${unique('pw')}@example.test`);
        await page.goto('/dashboard/settings');
        await page.getByLabel('Current password').fill(account.password);
        await page.getByLabel('New password', { exact: true }).fill('Changed-Pass-2026!');
        await page.getByLabel('Confirm new password').fill('Changed-Pass-2026!');
        await page.getByRole('button', { name: /Update password|Change password/ }).click();
        await expect(page.getByRole('status')).toBeVisible();
        await logout(page);
        await login(page, { email: account.email, password: 'Changed-Pass-2026!' });
    });

    test('non-admins cannot reach the site admin or another org', async ({ page }) => {
        await login(page, users.student);
        expect((await page.request.get('/dashboard/admin')).status()).toBe(403);
        expect([403, 404]).toContain((await page.request.get('/dashboard/organization/audit')).status());
    });
});
