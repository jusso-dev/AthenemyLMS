// Incrementally mirror certificates into a warehouse using cursor pagination.
// Certificates are listed newest first; stop once we reach the last id we already stored.
// Usage: ATHENEMY_API_KEY=… npx tsx mirror-certificates-to-warehouse.ts
import { readFile, writeFile } from 'node:fs/promises';

import { Athenemy, type Certificate } from '../typescript/src/index.js';

const athenemy = new Athenemy({ apiKey: process.env.ATHENEMY_API_KEY!, baseUrl: process.env.ATHENEMY_BASE_URL });
const statePath = '.certificates-state.json';

const state = JSON.parse(await readFile(statePath, 'utf8').catch(() => '{"last_id":0}')) as { last_id: number };
const fresh: Certificate[] = [];

for await (const certificate of athenemy.certificates.list({ limit: 100 })) {
    if (certificate.id <= state.last_id) break;
    fresh.push(certificate);
}

// Replace with your warehouse loader (BigQuery, Snowflake, Postgres…).
for (const certificate of fresh.reverse()) {
    console.log(
        JSON.stringify({
            id: certificate.id,
            number: certificate.certificate_number,
            user: certificate.user.email,
            course: certificate.course.slug,
        }),
    );
}

if (fresh.length) await writeFile(statePath, JSON.stringify({ last_id: Math.max(...fresh.map((c) => c.id)) }));
console.error(`Mirrored ${fresh.length} new certificates.`);
