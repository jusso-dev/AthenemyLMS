import { expect, test } from '@playwright/test';

import { firstLink, latestMailTo, login, logout, register, unique, users } from './helpers';

test.describe('authentication journeys', () => {
    test('home page renders and links to sign up @mobile', async ({ page }) => {
        await page.goto('/');
        await expect(page.getByRole('heading', { name: 'Wisdom, structured into courses.' })).toBeVisible();
        await expect(page.getByRole('link', { name: 'Athenemy home' }).first()).toBeVisible();
        await page.keyboard.press('Tab');
        await expect(page.getByRole('link', { name: 'Skip to content' })).toBeFocused();
    });

    test('guest is redirected from the dashboard to log in', async ({ page }) => {
        await page.goto('/dashboard');
        await expect(page).toHaveURL(/\/login$/);
    });

    test('a new visitor registers, lands on the dashboard and logs out @mobile', async ({ page }) => {
        const email = `${unique('learner')}@example.test`;
        await register(page, 'New Learner', email);
        await expect(page.getByRole('heading', { name: 'Dashboard' })).toBeVisible();
        await expect(page.getByText("You're not enrolled in anything yet")).toBeVisible();
        await logout(page);
    });

    test('registration validates duplicates and password confirmation', async ({ page }) => {
        await page.goto('/register');
        await page.getByLabel('Full name').fill('Dup');
        await page.getByLabel('Email').fill(users.student.email);
        await page.getByLabel('Password', { exact: true }).fill('Sup3r-Secret-Pass!');
        await page.getByLabel('Confirm password').fill('different-Pass-1');
        await page.getByRole('button', { name: 'Create account' }).click();
        await expect(page.getByRole('alert').first()).toBeVisible();
        await expect(page).toHaveURL(/\/register$/);
    });

    test('wrong password shows a generic error', async ({ page }) => {
        await page.goto('/login');
        await page.getByLabel('Email').fill(users.student.email);
        await page.getByLabel('Password').fill('wrong-password');
        await page.getByRole('button', { name: 'Log in' }).click();
        await expect(page.getByText('These credentials do not match our records.')).toBeVisible();
    });

    test('seeded users can log in', async ({ page }) => {
        await login(page, users.student);
        await expect(page.getByRole('navigation', { name: 'Dashboard' })).toBeVisible();
    });

    test('forgot password emails a working reset link', async ({ page }) => {
        const account = await register(page, 'Reset Me', `${unique('reset')}@example.test`);
        await logout(page);

        await page.goto('/forgot-password');
        await page.getByLabel('Email').fill(account.email);
        await page.getByRole('button', { name: 'Email reset link' }).click();
        await expect(page.getByRole('status')).toContainText('reset link');

        const mail = await latestMailTo(account.email, /Reset your password/);
        const link = firstLink(mail.Text, /https?:\/\/\S+\/reset-password\/\S+/);
        await page.goto(new URL(link).pathname + new URL(link).search);
        await page.getByLabel('New password').fill('An0ther-Secret-Pass!');
        await page.getByLabel('Confirm password').fill('An0ther-Secret-Pass!');
        await page.getByRole('button', { name: 'Reset password' }).click();
        await expect(page).toHaveURL(/\/login$/);

        await login(page, { email: account.email, password: 'An0ther-Secret-Pass!' });
    });
});
