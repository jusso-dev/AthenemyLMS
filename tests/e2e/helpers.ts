import { expect, type Page } from '@playwright/test';

export const users = {
    admin: { email: 'admin@athenemy.test', password: 'password', name: 'Ada Admin' },
    instructor: { email: 'instructor@athenemy.test', password: 'password', name: 'Iris Instructor' },
    student: { email: 'student@athenemy.test', password: 'password', name: 'Sam Student' },
};

const defaultE2ePassword = process.env.E2E_USER_PASSWORD ?? 'E2E-Dummy-Pass-2026!';

export const e2eUsers = {
    admin: {
        email: process.env.E2E_ADMIN_EMAIL ?? 'e2e-admin@athenemy.test',
        password: process.env.E2E_ADMIN_PASSWORD ?? defaultE2ePassword,
        name: 'E2E Admin',
    },
    instructor: {
        email: process.env.E2E_INSTRUCTOR_EMAIL ?? 'e2e-instructor@athenemy.test',
        password: process.env.E2E_INSTRUCTOR_PASSWORD ?? defaultE2ePassword,
        name: 'E2E Instructor',
    },
    student: {
        email: process.env.E2E_STUDENT_EMAIL ?? 'e2e-student@athenemy.test',
        password: process.env.E2E_STUDENT_PASSWORD ?? defaultE2ePassword,
        name: 'E2E Student',
    },
};

export const mailpitURL = process.env.E2E_MAILPIT_URL ?? 'http://127.0.0.1:58025';

export function unique(prefix: string) {
    return `${prefix}-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`;
}

export async function login(page: Page, user: { email: string; password: string }) {
    await page.goto('/login');
    await page.getByLabel('Email').fill(user.email);
    await page.getByLabel('Password').fill(user.password);
    await page.getByRole('button', { name: 'Log in' }).click();
    await expect(page).toHaveURL(/\/dashboard/);
}

export async function logout(page: Page) {
    const button = page.getByRole('button', { name: 'Log out' });
    if (await button.isVisible()) {
        await button.click();
    } else {
        await page.getByRole('button', { name: 'Open navigation' }).click();
        await page.getByRole('dialog').getByRole('button', { name: 'Log out' }).click();
    }
    await expect(page).toHaveURL(/\/$/);
}

export async function register(page: Page, name: string, email: string, password = 'Sup3r-Secret-Pass!') {
    await page.goto('/register');
    await page.getByLabel('Full name').fill(name);
    await page.getByLabel('Email').fill(email);
    await page.getByLabel('Password', { exact: true }).fill(password);
    await page.getByLabel('Confirm password').fill(password);
    await page.getByRole('button', { name: 'Create account' }).click();
    await expect(page).toHaveURL(/\/dashboard/);
    return { email, password, name };
}

export async function latestMailTo(email: string, subject?: RegExp) {
    for (let attempt = 0; attempt < 20; attempt++) {
        const res = await fetch(`${mailpitURL}/api/v1/search?query=${encodeURIComponent(`to:${email}`)}`);
        const data = (await res.json()) as { messages: { ID: string; Subject: string }[] };
        const match = data.messages.find((m) => !subject || subject.test(m.Subject));
        if (match) {
            const full = await fetch(`${mailpitURL}/api/v1/message/${match.ID}`);
            return (await full.json()) as { Subject: string; Text: string; HTML: string };
        }
        await new Promise((r) => setTimeout(r, 500));
    }
    throw new Error(`No email to ${email}${subject ? ` matching ${subject}` : ''}`);
}

export function firstLink(text: string, pattern: RegExp) {
    const match = text.match(pattern);
    if (!match) throw new Error(`No link matching ${pattern}`);
    return match[0];
}
