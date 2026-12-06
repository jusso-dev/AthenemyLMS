import { CircleAlert, CircleCheck, CircleX } from 'lucide-react';

import { LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import PublicLayout from '@/layouts/public-layout';
import { formatDate } from '@/lib/utils';

interface Props {
    certificate: {
        number: string;
        status: 'valid' | 'revoked' | 'not_found';
        learner: string | null;
        course: string | null;
        issuer: string | null;
        issued_at: string | null;
        revoked_at: string | null;
    };
}

const states = {
    valid: {
        icon: CircleCheck,
        tone: 'text-emerald-600',
        title: 'Valid certificate',
        body: 'This certificate was issued by Athenemy and is in good standing.',
    },
    revoked: {
        icon: CircleX,
        tone: 'text-destructive',
        title: 'Certificate revoked',
        body: 'This certificate was issued but has since been revoked.',
    },
    not_found: {
        icon: CircleAlert,
        tone: 'text-amber-600',
        title: 'Certificate not found',
        body: 'No public certificate matches this number. Check it and try again.',
    },
} as const;

export default function CertificateShow({ certificate }: Props) {
    const state = states[certificate.status];

    return (
        <PublicLayout title={`${state.title} — Athenemy`}>
            <section className="mx-auto max-w-2xl px-4 py-16 sm:px-6">
                <Card>
                    <CardHeader className="items-center text-center">
                        <state.icon className={`h-12 w-12 ${state.tone}`} aria-hidden="true" />
                        <CardTitle className="font-serif text-2xl">{state.title}</CardTitle>
                        <p className="text-sm text-muted-foreground">{state.body}</p>
                    </CardHeader>
                    <CardContent>
                        <dl className="grid gap-4 border-t pt-6 sm:grid-cols-2">
                            <Detail
                                label="Certificate number"
                                value={<span className="font-mono">{certificate.number}</span>}
                            />
                            {certificate.status !== 'not_found' ? (
                                <>
                                    <Detail label="Awarded to" value={certificate.learner} />
                                    <Detail label="Course" value={certificate.course} />
                                    <Detail label="Issued by" value={certificate.issuer} />
                                    <Detail
                                        label="Issued on"
                                        value={formatDate(certificate.issued_at, { dateStyle: 'long' })}
                                    />
                                    {certificate.revoked_at ? (
                                        <Detail
                                            label="Revoked on"
                                            value={formatDate(certificate.revoked_at, { dateStyle: 'long' })}
                                        />
                                    ) : null}
                                </>
                            ) : null}
                        </dl>
                        <div className="mt-8 flex justify-center">
                            <LinkButton href="/certificates/verify" variant="outline">
                                Verify another certificate
                            </LinkButton>
                        </div>
                    </CardContent>
                </Card>
            </section>
        </PublicLayout>
    );
}

function Detail({ label, value }: { label: string; value: React.ReactNode }) {
    return (
        <div>
            <dt className="text-xs font-medium tracking-wide text-muted-foreground uppercase">{label}</dt>
            <dd className="mt-1 font-medium">{value ?? '—'}</dd>
        </div>
    );
}
