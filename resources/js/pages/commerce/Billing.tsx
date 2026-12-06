import { Form } from '@inertiajs/react';
import { CreditCard, ExternalLink } from 'lucide-react';

import { PaymentStatusBadge, type PaymentStatus } from '@/components/commerce/payment-status-badge';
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

export default function Billing({ purchases, portal_available }: { purchases: Purchase[]; portal_available: boolean }) {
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
