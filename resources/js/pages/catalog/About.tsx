import { ArrowRight } from 'lucide-react';

import { LinkButton } from '@/components/ui/button';
import PublicLayout from '@/layouts/public-layout';

const values = [
    {
        title: 'Structure over noise',
        body: 'Courses, sections and lessons laid out so learners always know where they are and what comes next.',
    },
    {
        title: 'Ownership',
        body: 'Self-host on your own hardware with your own data. No lock-in, no per-seat surprises.',
    },
    {
        title: 'Evidence of learning',
        body: 'Assessments, completion rules and verifiable certificates that stand up to scrutiny.',
    },
];

export default function About() {
    return (
        <PublicLayout title="About — Athenemy">
            <section className="mx-auto max-w-3xl px-4 py-16 sm:px-6">
                <p className="text-sm font-medium tracking-wide text-gold-ink uppercase">About</p>
                <h1 className="mt-1 font-serif text-4xl font-semibold tracking-tight">About Athenemy</h1>
                <div className="mt-6 flex flex-col gap-5 text-lg leading-8 text-muted-foreground">
                    <p>
                        Athenemy is a learning management system for creators, schools and teams that want ownership of
                        their learning platform.
                    </p>
                    <p>
                        The name blends Athena, the Greek goddess of wisdom, with academy. The product borrows that
                        sense of calm structure without turning the interface into a mythology theme.
                    </p>
                    <p>It is open infrastructure: readable, documented and explicit about the services it needs.</p>
                </div>

                <h2 className="mt-12 font-serif text-2xl font-semibold">What we value</h2>
                <ul className="mt-4 grid gap-4 sm:grid-cols-3">
                    {values.map((value) => (
                        <li key={value.title} className="rounded-lg border bg-card p-5">
                            <h3 className="font-semibold">{value.title}</h3>
                            <p className="mt-1 text-sm text-muted-foreground">{value.body}</p>
                        </li>
                    ))}
                </ul>

                <div className="mt-12 flex flex-wrap gap-3">
                    <LinkButton href="/courses">
                        Browse courses <ArrowRight className="h-4 w-4" aria-hidden="true" />
                    </LinkButton>
                    <LinkButton href="/pricing" variant="outline">
                        See pricing
                    </LinkButton>
                </div>
            </section>
        </PublicLayout>
    );
}
