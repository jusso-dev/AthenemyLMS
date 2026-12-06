import { CheckCircle2, CircleAlert, CircleX } from 'lucide-react';

import { BadgeMedal } from '@/components/badges/badge-medal';
import type { AwardState } from '@/components/badges/types';
import { Card, CardContent } from '@/components/ui/card';
import PublicLayout from '@/layouts/public-layout';
import { formatDate } from '@/lib/utils';

interface Assertion {
    uuid: string;
    state: AwardState;
    badge_name: string;
    badge_description: string;
    criteria: string;
    issuer: string;
    course: string | null;
    recipient: string;
    issued_at: string;
    expires_at: string | null;
    revoked_at: string | null;
    revocation_reason: string | null;
    image_url: string;
    json_url: string;
    download_url: string;
    credential_url: string;
    share_url: string;
}

const verdicts = {
    valid: { icon: CheckCircle2, title: 'Verified badge', tone: 'text-emerald-700 dark:text-emerald-300' },
    expired: { icon: CircleAlert, title: 'This badge has expired', tone: 'text-amber-700 dark:text-amber-300' },
    revoked: { icon: CircleX, title: 'This badge was revoked', tone: 'text-red-700 dark:text-red-300' },
} as const;

export default function Assertion({ assertion }: { assertion: Assertion }) {
    const verdict = verdicts[assertion.state];

    return (
        <PublicLayout title={`${assertion.badge_name} · Badge verification`}>
            <section className="mx-auto max-w-3xl px-4 py-12 sm:px-6">
                <Card>
                    <CardContent className="grid gap-6 pt-8 sm:grid-cols-[auto_1fr]">
                        <BadgeMedal
                            src={assertion.image_url}
                            name={assertion.badge_name}
                            className="h-40 w-40 justify-self-center"
                        />
                        <div className="grid content-start gap-3">
                            <p
                                className={`flex items-center gap-2 text-sm font-semibold ${verdict.tone}`}
                                role="status"
                            >
                                <verdict.icon className="h-5 w-5" aria-hidden="true" />
                                {verdict.title}
                            </p>
                            <h1 className="font-serif text-3xl font-semibold">{assertion.badge_name}</h1>
                            <p className="text-muted-foreground">{assertion.badge_description}</p>
                            <dl className="grid grid-cols-[8rem_1fr] gap-x-4 gap-y-2 text-sm">
                                <dt className="text-muted-foreground">Awarded to</dt>
                                <dd className="font-medium">{assertion.recipient}</dd>
                                <dt className="text-muted-foreground">Issued by</dt>
                                <dd>{assertion.issuer}</dd>
                                {assertion.course ? (
                                    <>
                                        <dt className="text-muted-foreground">Course</dt>
                                        <dd>{assertion.course}</dd>
                                    </>
                                ) : null}
                                <dt className="text-muted-foreground">Issued on</dt>
                                <dd>{formatDate(assertion.issued_at)}</dd>
                                {assertion.expires_at ? (
                                    <>
                                        <dt className="text-muted-foreground">
                                            {assertion.state === 'expired' ? 'Expired on' : 'Expires on'}
                                        </dt>
                                        <dd>{formatDate(assertion.expires_at)}</dd>
                                    </>
                                ) : null}
                                {assertion.revoked_at ? (
                                    <>
                                        <dt className="text-muted-foreground">Revoked on</dt>
                                        <dd>
                                            {formatDate(assertion.revoked_at)}
                                            {assertion.revocation_reason ? ` — ${assertion.revocation_reason}` : ''}
                                        </dd>
                                    </>
                                ) : null}
                            </dl>
                            <div className="rounded-md bg-muted/50 p-3 text-sm">
                                <h2 className="mb-1 font-semibold">Criteria</h2>
                                <p>{assertion.criteria}</p>
                            </div>
                            <p className="flex flex-wrap gap-x-4 gap-y-1 text-xs text-muted-foreground">
                                <a href={assertion.json_url} className="underline hover:text-foreground">
                                    Open Badges 2.0 assertion
                                </a>
                                {assertion.state !== 'revoked' ? (
                                    <>
                                        <a href={assertion.credential_url} className="underline hover:text-foreground">
                                            Open Badges 3.0 credential
                                        </a>
                                        <a href={assertion.download_url} className="underline hover:text-foreground">
                                            Download baked image
                                        </a>
                                    </>
                                ) : null}
                            </p>
                        </div>
                    </CardContent>
                </Card>
            </section>
        </PublicLayout>
    );
}
