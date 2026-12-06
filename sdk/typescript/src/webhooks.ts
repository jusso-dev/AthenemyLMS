import { createHmac, timingSafeEqual } from 'node:crypto';

import type { WebhookEvent } from './types.js';

export class WebhookSignatureError extends Error {
    constructor(message: string) {
        super(message);
        this.name = 'WebhookSignatureError';
    }
}

/** HMAC-SHA256 of `<timestamp>.<body>` as hex, the `v1` part of `Athenemy-Signature`. */
export function sign(secret: string, timestamp: number, body: string): string {
    return createHmac('sha256', secret).update(`${timestamp}.${body}`).digest('hex');
}

export function signatureHeader(secret: string, body: string, timestamp = Math.floor(Date.now() / 1000)): string {
    return `t=${timestamp},v1=${sign(secret, timestamp, body)}`;
}

/**
 * Verifies `Athenemy-Signature` against the raw request body and returns the parsed event.
 * Pass the body exactly as received (before JSON parsing). Throws `WebhookSignatureError`.
 */
export function verifyWebhook<T = Record<string, unknown>>(
    secret: string,
    header: string | null | undefined,
    rawBody: string | Buffer,
    options: { toleranceSeconds?: number; now?: number } = {},
): WebhookEvent<T> {
    if (!header) throw new WebhookSignatureError('Missing Athenemy-Signature header.');

    const body = typeof rawBody === 'string' ? rawBody : rawBody.toString('utf8');
    let timestamp = 0;
    const signatures: string[] = [];
    for (const part of header.split(',')) {
        const [key, value] = part.trim().split('=', 2);
        if (key === 't') timestamp = Number(value);
        if (key === 'v1' && value) signatures.push(value);
    }

    const now = options.now ?? Math.floor(Date.now() / 1000);
    if (!timestamp || Math.abs(now - timestamp) > (options.toleranceSeconds ?? 300)) {
        throw new WebhookSignatureError('Signature timestamp is outside the tolerance window.');
    }

    const expected = Buffer.from(sign(secret, timestamp, body), 'hex');
    const valid = signatures.some((signature) => {
        const given = Buffer.from(signature, 'hex');
        return given.length === expected.length && timingSafeEqual(given, expected);
    });
    if (!valid) throw new WebhookSignatureError('Signature does not match.');

    return JSON.parse(body) as WebhookEvent<T>;
}
