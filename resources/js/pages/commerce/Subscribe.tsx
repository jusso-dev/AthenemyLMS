import { Form } from '@inertiajs/react';
import { AlertTriangle, BookOpen, CheckCircle2, Repeat } from 'lucide-react';

import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatMoney } from '@/lib/utils';

interface Props {
    plan: {
        id: number;
        slug: string;
        title: string;
        description: string | null;
        price_cents: number;
        currency: string;
        interval: 'month' | 'year';
        organization: string;
        all_courses: boolean;
    };
    courses: string[];
    subscribed: boolean;
    payments_available: boolean;
    simulated: boolean;
}

export default function Subscribe({ plan, courses, subscribed, payments_available, simulated }: Props) {
    const price = `${formatMoney(plan.price_cents, plan.currency)} / ${plan.interval}`;

    return (
        <AppLayout title={`Subscribe · ${plan.title}`}>
            <PageHeader
                eyebrow={`${plan.organization} membership`}
                title={plan.title}
                description={plan.description ?? undefined}
            />
            <div className="grid gap-6 lg:grid-cols-[1fr_22rem]">
                <Card>
                    <CardHeader>
                        <CardTitle>
                            {plan.all_courses ? 'Every course, while you subscribe' : 'Courses included'}
                        </CardTitle>
                        <CardDescription>
                            Access stays open while your subscription is active and pauses if a payment fails.
                        </CardDescription>
                    </CardHeader>
                    <CardContent>
                        <ul className="grid gap-2">
                            {courses.map((title) => (
                                <li key={title} className="flex items-center gap-2 text-sm">
                                    <BookOpen className="h-4 w-4 text-gold" aria-hidden="true" />
                                    {title}
                                </li>
                            ))}
                        </ul>
                    </CardContent>
                </Card>
                <Card>
                    <CardHeader>
                        <CardTitle className="flex items-center gap-2">
                            <Repeat className="h-4 w-4 text-gold" aria-hidden="true" /> Subscription
                        </CardTitle>
                    </CardHeader>
                    <CardContent className="grid gap-4">
                        <p className="text-2xl font-semibold tabular-nums">{price}</p>
                        {subscribed ? (
                            <>
                                <p
                                    role="status"
                                    className="flex items-start gap-2 rounded-md border border-success/25 bg-success-soft p-3 text-sm text-foreground"
                                >
                                    <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0" aria-hidden="true" />
                                    You're already subscribed.
                                </p>
                                <LinkButton href="/dashboard/billing" variant="outline">
                                    Manage subscription
                                </LinkButton>
                            </>
                        ) : !payments_available ? (
                            <p
                                role="alert"
                                className="flex items-start gap-2 rounded-md border border-warning/25 bg-warning-soft p-3 text-sm text-foreground"
                            >
                                <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0" aria-hidden="true" />
                                Payments are not configured.
                            </p>
                        ) : (
                            <Form action={`/subscriptions/${plan.id}`} method="post">
                                {({ processing }) => (
                                    <div className="grid gap-2">
                                        <Button type="submit" variant="gold" disabled={processing} className="w-full">
                                            {processing ? 'Starting checkout…' : `Subscribe for ${price}`}
                                        </Button>
                                        <p className="text-center text-xs text-muted-foreground">
                                            {simulated
                                                ? 'Development mode: payment will be simulated.'
                                                : 'Secure recurring payment by Stripe. Cancel any time.'}
                                        </p>
                                    </div>
                                )}
                            </Form>
                        )}
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
