import { Form, usePoll } from '@inertiajs/react';
import { CheckCircle2, Clock, Sparkles, XCircle } from 'lucide-react';
import { useEffect } from 'react';

import { PaymentStatusBadge, type PaymentStatus } from '@/components/commerce/payment-status-badge';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import AppLayout from '@/layouts/app-layout';
import { formatMoney } from '@/lib/utils';

interface Upsell {
    course_id: number;
    title: string;
    headline: string;
    price_cents: number;
    list_price_cents: number;
    currency: string;
}

interface Props {
    upsell: Upsell | null;
    payment: {
        id: number;
        status: PaymentStatus;
        amount_cents: number;
        discount_cents: number;
        currency: string;
        product: string;
        courses: { title: string; slug: string }[];
    };
}

export default function Success({ payment, upsell }: Props) {
    const pending = payment.status === 'pending';
    const { stop } = usePoll(2000, { only: ['payment'] }, { autoStart: pending });

    useEffect(() => {
        if (!pending) stop();
    }, [pending, stop]);

    const paid = payment.status === 'paid' || payment.status === 'partially_refunded';

    return (
        <AppLayout title="Checkout">
            <Card className="mx-auto max-w-xl">
                <CardHeader className="items-center text-center">
                    {paid ? (
                        <CheckCircle2 className="h-10 w-10 text-success" aria-hidden="true" />
                    ) : pending ? (
                        <Clock className="h-10 w-10 animate-pulse text-gold" aria-hidden="true" />
                    ) : (
                        <XCircle className="h-10 w-10 text-destructive" aria-hidden="true" />
                    )}
                    <CardTitle className="font-serif text-xl font-semibold">
                        {paid ? "You're enrolled!" : pending ? 'Confirming your payment…' : 'Payment not completed'}
                    </CardTitle>
                    <CardDescription aria-live="polite">
                        {paid
                            ? `Thanks for purchasing ${payment.product}. A receipt is on its way to your inbox.`
                            : pending
                              ? 'Stripe is confirming your payment. This page refreshes automatically.'
                              : 'Your payment did not go through and you have not been charged access.'}
                    </CardDescription>
                </CardHeader>
                <CardContent className="grid gap-4">
                    <dl className="grid gap-2 rounded-md border p-4 text-sm">
                        <div className="flex justify-between">
                            <dt className="text-muted-foreground">Order</dt>
                            <dd>#{payment.id}</dd>
                        </div>
                        <div className="flex justify-between">
                            <dt className="text-muted-foreground">Status</dt>
                            <dd>
                                <PaymentStatusBadge status={payment.status} />
                            </dd>
                        </div>
                        {payment.discount_cents > 0 ? (
                            <div className="flex justify-between">
                                <dt className="text-muted-foreground">Discount</dt>
                                <dd className="tabular-nums">
                                    −{formatMoney(payment.discount_cents, payment.currency)}
                                </dd>
                            </div>
                        ) : null}
                        <div className="flex justify-between font-semibold">
                            <dt>Total</dt>
                            <dd className="tabular-nums">{formatMoney(payment.amount_cents, payment.currency)}</dd>
                        </div>
                    </dl>
                    {paid ? (
                        <div className="grid gap-2">
                            {payment.courses.map((course) => (
                                <LinkButton
                                    key={course.slug}
                                    href={`/learn/${course.slug}`}
                                    variant={payment.courses.length === 1 ? 'default' : 'outline'}
                                >
                                    Start {course.title}
                                </LinkButton>
                            ))}
                        </div>
                    ) : (
                        <LinkButton href="/dashboard/billing" variant="outline">
                            View billing
                        </LinkButton>
                    )}
                </CardContent>
            </Card>
            {paid && upsell ? (
                <Card className="mx-auto mt-6 max-w-xl border-gold">
                    <CardHeader>
                        <div className="flex items-center gap-2 text-sm font-medium text-gold">
                            <Sparkles className="h-4 w-4" aria-hidden="true" /> Special offer
                        </div>
                        <CardTitle>{upsell.headline}</CardTitle>
                        <CardDescription>
                            Add <strong>{upsell.title}</strong> for {formatMoney(upsell.price_cents, upsell.currency)}
                            {upsell.price_cents < upsell.list_price_cents
                                ? ` (usually ${formatMoney(upsell.list_price_cents, upsell.currency)})`
                                : ''}
                            .
                        </CardDescription>
                    </CardHeader>
                    <CardContent>
                        <Form action={`/checkout/${payment.id}/upsell`} method="post">
                            {({ processing }) => (
                                <Button type="submit" variant="gold" disabled={processing}>
                                    {processing ? 'Starting checkout…' : `Add ${upsell.title}`}
                                </Button>
                            )}
                        </Form>
                    </CardContent>
                </Card>
            ) : null}
        </AppLayout>
    );
}
