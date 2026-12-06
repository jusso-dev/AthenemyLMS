import { createHmac } from 'node:crypto';
import { createServer, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';

import { expect, test, type Page } from '@playwright/test';

import { firstLink, latestMailTo, login, logout, register, unique, users } from './helpers';

const BASE32 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';

function base32Decode(input: string) {
    let bits = 0;
    let value = 0;
    const bytes: number[] = [];
    for (const char of input.replace(/=+$/, '').toUpperCase()) {
        value = (value << 5) | BASE32.indexOf(char);
        bits += 5;
        if (bits >= 8) {
            bits -= 8;
            bytes.push((value >>> bits) & 0xff);
        }
    }
    return Buffer.from(bytes);
}

function totp(secret: string, offsetSteps = 0) {
    const step = Math.floor(Date.now() / 1000 / 30) + offsetSteps;
    const counter = Buffer.alloc(8);
    counter.writeBigUInt64BE(BigInt(step));
    const hash = createHmac('sha1', base32Decode(secret)).update(counter).digest();
    const offset = hash[hash.length - 1] & 0x0f;
    const binary = hash.readUInt32BE(offset) & 0x7fffffff;
    return String(binary % 1_000_000).padStart(6, '0');
}

async function waitForNextStep() {
    const msIntoStep = Date.now() % 30_000;
    await new Promise((resolve) => setTimeout(resolve, 30_000 - msIntoStep + 500));
}

async function enrolInTwoFactor(page: Page) {
    await page.goto('/dashboard/settings');
    await page.getByRole('button', { name: 'Set up two-factor authentication' }).click();
    await expect(page.getByRole('img', { name: 'QR code for your authenticator app' })).toBeVisible();
    const secret = (await page.getByLabel('Setup key').textContent())?.trim() ?? '';
    expect(secret).toMatch(/^[A-Z2-7]{32}$/);

    await page.getByLabel('Authentication code').fill(totp(secret));
    await page.getByRole('button', { name: 'Confirm and turn on' }).click();
    await expect(page.getByRole('list', { name: 'Recovery codes' }).getByRole('listitem')).toHaveCount(10);
    const recoveryCodes = await page
        .getByRole('list', { name: 'Recovery codes' })
        .getByRole('listitem')
        .allTextContents();
    return { secret, recoveryCodes };
}

test.describe('enterprise readiness', () => {
    test('a user enrols in two-factor authentication and must pass the challenge to log in', async ({ page }) => {
        test.setTimeout(120_000);
        const user = await register(page, 'Mfa User', `${unique('mfa')}@example.test`);
        const { secret, recoveryCodes } = await enrolInTwoFactor(page);
        await logout(page);

        await page.goto('/login');
        await page.getByLabel('Email').fill(user.email);
        await page.getByLabel('Password').fill(user.password);
        await page.getByRole('button', { name: 'Log in' }).click();
        await expect(page).toHaveURL(/\/two-factor-challenge$/);

        await page.goto('/dashboard');
        await expect(page).toHaveURL(/\/login$/);

        await page.goto('/two-factor-challenge');
        await page.getByLabel('Authentication code').fill('000000');
        await page.getByRole('button', { name: 'Verify' }).click();
        await expect(page.getByText("That code isn't valid")).toBeVisible();

        await waitForNextStep();
        await page.getByLabel('Authentication code').fill(totp(secret));
        await page.getByRole('button', { name: 'Verify' }).click();
        await expect(page).toHaveURL(/\/dashboard/);
        await logout(page);

        await page.goto('/login');
        await page.getByLabel('Email').fill(user.email);
        await page.getByLabel('Password').fill(user.password);
        await page.getByRole('button', { name: 'Log in' }).click();
        await page.getByRole('button', { name: 'Use a recovery code' }).click();
        await page.getByLabel('Recovery code').fill(recoveryCodes[0]);
        await page.getByRole('button', { name: 'Verify' }).click();
        await expect(page).toHaveURL(/\/dashboard/);
        await page.goto('/dashboard/settings');
        await expect(page.getByText('9 recovery codes left.')).toBeVisible();
    });

    test('an organisation requiring MFA sends its owner to enrol before admin pages', async ({ page }) => {
        test.setTimeout(120_000);
        await register(page, 'Strict Owner', `${unique('strict')}@example.test`);
        await page.goto('/onboarding/organization');
        await page.getByLabel('Organisation name').fill(`Strict ${unique('o')}`);
        await page.getByRole('button', { name: 'Create organisation' }).click();
        await expect(page).toHaveURL(/\/dashboard/);

        await page.goto('/dashboard/organization/privacy');
        await page.getByLabel('Require multi-factor authentication for owners and admins').check();
        await page.getByRole('button', { name: /Save/ }).click();
        await expect(page).toHaveURL(/\/dashboard\/settings$/);
        await expect(
            page.getByText('An organisation you administer requires two-factor authentication.'),
        ).toBeVisible();

        await page.goto('/dashboard/organization');
        await expect(page).toHaveURL(/\/dashboard\/settings$/);

        await enrolInTwoFactor(page);
        await page.goto('/dashboard/organization');
        await expect(page).toHaveURL(/\/dashboard\/organization$/);
        await expect(page.getByRole('heading', { name: 'Members' })).toBeVisible();
    });

    test('a member given an analyst custom role sees analytics but not course management', async ({ page }) => {
        test.setTimeout(120_000);
        const analyst = await register(page, 'Ana Analyst', `${unique('analyst')}@example.test`);
        await logout(page);

        await login(page, users.admin);
        await page.goto('/dashboard/organization/invitations');
        await page.getByLabel('Email').fill(analyst.email);
        await page.getByRole('button', { name: 'Send invitation' }).click();
        await expect(page.getByText(analyst.email).first()).toBeVisible();
        await logout(page);

        const mail = await latestMailTo(analyst.email, /invited to join/);
        const invitePath = new URL(firstLink(mail.Text, /https?:\/\/\S+\/invitations\/[A-Za-z0-9_-]+/)).pathname;
        await login(page, analyst);
        await page.goto(invitePath);
        await page.getByRole('button', { name: /Accept and join/ }).click();
        await expect(page).toHaveURL(/\/dashboard/);
        const nav = page.getByRole('navigation', { name: 'Dashboard' });
        await expect(nav.getByRole('link', { name: 'Analytics' })).toHaveCount(0);
        await logout(page);

        const roleName = `Analyst ${unique('r')}`;
        await login(page, users.admin);
        await page.goto('/dashboard/organization/roles');
        await page.getByLabel('Role name').first().fill(roleName);
        await page
            .getByRole('checkbox', { name: /View analytics and reports/ })
            .first()
            .check();
        await page.getByRole('button', { name: 'Create role' }).click();
        await expect(page.getByText(`Role "${roleName}" created.`)).toBeVisible();

        await page.goto('/dashboard/organization');
        const row = page.getByRole('row').filter({ hasText: analyst.email });
        await row.getByLabel(`Custom role for ${analyst.name}`).selectOption({ label: roleName });
        await row.getByRole('button', { name: 'Save' }).click();
        await expect(page.getByText('Member updated.')).toBeVisible();
        await logout(page);

        await login(page, analyst);
        await expect(nav.getByRole('link', { name: 'Analytics' })).toBeVisible();
        await expect(nav.getByRole('link', { name: 'Manage courses' })).toHaveCount(0);
        await nav.getByRole('link', { name: 'Analytics' }).click();
        await expect(page).toHaveURL(/\/dashboard\/analytics/);
        await expect(page.getByRole('heading', { name: 'Analytics' }).first()).toBeVisible();

        const response = await page.request.get('/dashboard/site');
        expect(response.status()).toBe(404);
    });

    test('the course embed loads inside an iframe on another origin', async ({ page, baseURL }) => {
        const embedURL = `${baseURL}/embed/academy/courses?limit=3&layout=list`;
        const server: Server = createServer((_request, response) => {
            response.writeHead(200, { 'content-type': 'text/html' });
            response.end(
                `<!doctype html><title>Partner site</title><h1>Partner site</h1><iframe title="Academy courses" src="${embedURL}" width="800" height="600"></iframe>`,
            );
        });
        await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
        const { port } = server.address() as AddressInfo;

        try {
            const partnerOrigin = `http://localhost:${port}`;
            expect(new URL(partnerOrigin).origin).not.toBe(new URL(baseURL ?? '').origin);
            await page.goto(`${partnerOrigin}/`);
            await expect(page.getByRole('heading', { name: 'Partner site' })).toBeVisible();

            const frame = page.frameLocator('iframe[title="Academy courses"]');
            await expect(frame.getByRole('link').first()).toBeVisible();
        } finally {
            server.close();
        }
    });
});
