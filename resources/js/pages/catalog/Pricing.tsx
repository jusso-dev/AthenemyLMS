import { Check } from 'lucide-react';

import { Badge } from '@/components/ui/badge';
import { LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import PublicLayout from '@/layouts/public-layout';
import { cn } from '@/lib/utils';

const plans = [
    {
        name: 'Self-host',
        price: '$0',
        cadence: 'forever',
        description: 'Run Athenemy on your own infrastructure with your own Postgres, storage and Stripe accounts.',
        features: ['Unlimited courses and learners', 'Certificates and SCORM', 'Public API and webhooks'],
        cta: { label: 'Get started', href: '/register' },
        featured: true,
    },
    {
        name: 'Team',
        price: '$79',
        cadence: 'per month',
        description: 'A hosted workspace for small course teams that want us to run the servers.',
        features: ['Everything in Self-host', 'Managed backups and upgrades', 'Email support'],
        cta: { label: 'Start a trial', href: '/register' },
        featured: false,
    },
    {
        name: 'Organisation',
        price: 'Custom',
        cadence: 'annual',
        description: 'Multi-instructor academies with SSO, data residency and an agreed support plan.',
        features: ['Everything in Team', 'Custom roles and audit exports', 'Priority support'],
        cta: { label: 'Talk to us', href: '/about' },
        featured: false,
    },
];

export default function Pricing() {
    return (
        <PublicLayout title="Pricing — Athenemy">
            <section className="mx-auto max-w-6xl px-4 py-16 sm:px-6">
                <p className="text-sm font-medium tracking-wide text-gold-ink uppercase">Pricing</p>
                <h1 className="mt-1 font-serif text-4xl font-semibold tracking-tight">Simple, honest pricing</h1>
                <p className="mt-3 max-w-2xl text-muted-foreground">
                    Athenemy is free to self-host. Hosted plans cover running it for you. Course prices set by
                    instructors are separate.
                </p>

                <div className="mt-10 grid gap-6 md:grid-cols-3">
                    {plans.map((plan) => (
                        <Card key={plan.name} className={cn('flex flex-col', plan.featured && 'ring-2 ring-gold')}>
                            <CardHeader>
                                <div className="flex items-center justify-between">
                                    <CardTitle>{plan.name}</CardTitle>
                                    {plan.featured ? <Badge variant="gold">Most popular</Badge> : null}
                                </div>
                                <p className="mt-2">
                                    <span className="text-4xl font-semibold">{plan.price}</span>{' '}
                                    <span className="text-sm text-muted-foreground">{plan.cadence}</span>
                                </p>
                                <p className="text-sm text-muted-foreground">{plan.description}</p>
                            </CardHeader>
                            <CardContent className="flex-1">
                                <ul className="flex flex-col gap-2 text-sm">
                                    {plan.features.map((feature) => (
                                        <li key={feature} className="flex items-start gap-2">
                                            <Check
                                                className="mt-0.5 h-4 w-4 shrink-0 text-emerald-600"
                                                aria-hidden="true"
                                            />
                                            {feature}
                                        </li>
                                    ))}
                                </ul>
                            </CardContent>
                            <CardFooter>
                                <LinkButton
                                    href={plan.cta.href}
                                    variant={plan.featured ? 'default' : 'outline'}
                                    className="w-full"
                                >
                                    {plan.cta.label}
                                </LinkButton>
                            </CardFooter>
                        </Card>
                    ))}
                </div>
            </section>
        </PublicLayout>
    );
}
