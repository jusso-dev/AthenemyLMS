// Bulk-enrol existing organisation members from a CSV of `email,course_id` rows.
// Usage: ATHENEMY_API_KEY=ath_live_… ATHENEMY_BASE_URL=http://localhost:8000/api/v1 npx tsx sync-members-from-csv.ts members.csv
import { readFile } from 'node:fs/promises';

import { Athenemy, AthenemyError } from '../typescript/src/index.js';

const athenemy = new Athenemy({ apiKey: process.env.ATHENEMY_API_KEY!, baseUrl: process.env.ATHENEMY_BASE_URL });

const csv = await readFile(process.argv[2] ?? 'members.csv', 'utf8');
const rows = csv
    .split(/\r?\n/)
    .slice(1)
    .map((line) => line.split(',').map((cell) => cell.trim()))
    .filter(([email, courseId]) => email && courseId);

let enrolled = 0;
for (const [email, courseId] of rows) {
    try {
        await athenemy.enrollments.create({ course_id: Number(courseId), email });
        enrolled++;
    } catch (error) {
        if (error instanceof AthenemyError)
            console.error(`${email}: ${error.code} — ${error.message} (request ${error.requestId})`);
        else throw error;
    }
}

console.log(`Enrolled ${enrolled} of ${rows.length} rows.`);
