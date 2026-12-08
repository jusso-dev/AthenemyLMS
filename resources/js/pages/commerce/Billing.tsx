import { Form } from '@inertiajs/react';
import { CreditCard, ExternalLink, Repeat } from 'lucide-react';

import { PaymentStatusBadge, type PaymentStatus } from '@/components/commerce/payment-status-badge';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDate, formatMoney } from '@/lib/utils';

interface Purchase {
    id: number;
    product: string;
    status: PaymentStatus;
    amount_cents: number;
    refunded_amount_cents: number;
    currency: string;
    created_at: string;
}

interface SubscriptionRow {
    id: number;
    plan: string;
    status: 'trialing' | 'active' | 'past_due' | 'unpaid' | 'paused' | 'canceled' | 'incomplete_expired';
    price_cents: number;
    currency: string;
    interval: string;
    current_period_end: string | null;
    cancel_at_period_end: boolean;
    simulated: boolean;
    courses: string[];
}

const subscriptionLabels: Record<SubscriptionRow['status'], string> = {
    trialing: 'Trial',
    active: 'Active',
    past_due: 'Payment failed — access paused',
    unpaid: 'Unpaid — access paused',
    paused: 'Paused',
    canceled: 'Cancelled',
    incomplete_expired: 'Expired',
};

export default function Billing({
    purchases,
    subscriptions,
    portal_available,
}: {
    purchases: Purchase[];
    subscriptions: SubscriptionRow[];
    portal_available: boolean;
}) {
    return (
        <AppLayout title="Billing">
            <PageHeader title="Billing" description="Your purchases, receipts and payment methods." />
            <div className="grid gap-6">
                <Card>
                    <CardHeader>
                        <CardTitle>Customer portal</CardTitle>
                        <CardDescription>
                            Stripe hosts your invoices, saved payment methods and billing details.
                        </CardDescription>
                    </CardHeader>
                    <CardContent>
                        {portal_available ? (
                            <Form action="/billing/portal" method="post">
                                {({ processing }) => (
                                    <Button type="submit" variant="outline" disabled={processing}>
                                        <ExternalLink className="h-4 w-4" aria-hidden="true" />
                                        {processing ? 'Opening…' : 'Open billing portal'}
                                    </Button>
                                )}
                            </Form>
                        ) : (
                            <p role="status" className="text-sm text-muted-foreground">
                                Payments are not configured, so the billing portal is unavailable.
                            </p>
                        )}
                    </CardContent>
                </Card>

                {subscriptions.length > 0 ? (
                    <Card>
                        <CardHeader>
                            <CardTitle className="flex items-center gap-2">
                                <Repeat className="h-4 w-4 text-gold" aria-hidden="true" /> Subscriptions
                            </CardTitle>
                            <CardDescription>Manage payment methods or cancel in the billing portal.</CardDescription>
                        </CardHeader>
                        <CardContent className="grid gap-3">
                            {subscriptions.map((subscription) => {
                                const live = subscription.status === 'active' || subscription.status === 'trialing';
                                return (
                                    <div
                                        key={subscription.id}
                                        className="flex flex-wrap items-start justify-between gap-3 rounded-md border p-3 text-sm"
                                    >
                                        <div className="grid gap-1">
                                            <div className="flex flex-wrap items-center gap-2 font-medium">
                                                {subscription.plan}
                                                <Badge variant={live ? 'success' : 'warning'}>
                                                    {subscriptionLabels[subscription.status]}
                                                </Badge>
                                            </div>
                                            <span className="text-muted-foreground">
                                                {formatMoney(subscription.price_cents, subscription.currency)} /{' '}
                                                {subscription.interval}
                                                {subscription.current_period_end && live
                                                    ? ` · ${subscription.cancel_at_period_end ? 'ends' : 'renews'} ${formatDate(subscription.current_period_end)}`
                                                    : ''}
                                            </span>
                                            <span className="text-xs text-muted-foreground">
                                                Includes: {subscription.courses.join(', ') || 'no courses yet'}
                                            </span>
                                        </div>
                                        {subscription.simulated && live ? (
                                            <Form action={`/subscriptions/simulate/${subscription.id}`} method="delete">
                                                {({ processing }) => (
                                                    <Button
                                                        type="submit"
                                                        size="sm"
                                                        variant="outline"
                                                        disabled={processing}
                                                    >
                                                        Cancel subscription
                                                    </Button>
                                                )}
                                            </Form>
                                        ) : portal_available ? (
                                            <Form action="/billing/portal" method="post">
                                                {({ processing }) => (
                                                    <Button
                                                        type="submit"
                                                        size="sm"
                                                        variant="outline"
                                                        disabled={processing}
                                                    >
                                                        <ExternalLink className="h-4 w-4" aria-hidden="true" />
                                                        Manage subscription
                                                    </Button>
                                                )}
                                            </Form>
                                        ) : null}
                                    </div>
                                );
                            })}
                        </CardContent>
                    </Card>
                ) : null}

                {purchases.length === 0 ? (
                    <EmptyState
                        icon={<CreditCard className="h-8 w-8" />}
                        title="No purchases yet"
                        description="Courses and bundles you buy will appear here."
                    />
                ) : (
                    <Table>
                        <caption className="sr-only">Purchase history</caption>
                        <thead>
                            <tr>
                                <Th>Order</Th>
                                <Th>Product</Th>
                                <Th>Date</Th>
                                <Th>Status</Th>
                                <Th className="text-right">Amount</Th>
                            </tr>
                        </thead>
                        <tbody>
                            {purchases.map((purchase) => (
                                <tr key={purchase.id}>
                                    <Td>#{purchase.id}</Td>
                                    <Td>{purchase.product}</Td>
                                    <Td>{formatDate(purchase.created_at)}</Td>
                                    <Td>
                                        <PaymentStatusBadge status={purchase.status} />
                                    </Td>
                                    <Td className="text-right tabular-nums">
                                        {formatMoney(purchase.amount_cents, purchase.currency)}
                                        {purchase.refunded_amount_cents > 0 ? (
                                            <div className="text-xs text-muted-foreground">
                                                −{formatMoney(purchase.refunded_amount_cents, purchase.currency)}{' '}
                                                refunded
                                            </div>
                                        ) : null}
                                    </Td>
                                </tr>
                            ))}
                        </tbody>
                    </Table>
                )}
            </div>
        </AppLayout>
    );
}
