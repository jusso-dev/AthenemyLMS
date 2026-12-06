import { Form } from '@inertiajs/react';
import { FlaskConical } from 'lucide-react';

import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import AppLayout from '@/layouts/app-layout';
import { formatMoney } from '@/lib/utils';

interface Props {
    payment: { id: number; amount_cents: number; currency: string; product: string };
    cancel_url: string;
    retry_url: string;
}

export default function SimulatedPayment({ payment, cancel_url }: Props) {
    return (
        <AppLayout title="Simulated payment">
            <Card className="mx-auto max-w-xl">
                <CardHeader>
                    <div className="flex items-center gap-2 text-sm font-medium text-warning">
                        <FlaskConical className="h-4 w-4" aria-hidden="true" />
                        Development only — no real money moves
                    </div>
                    <CardTitle className="font-serif text-xl font-semibold">Simulated payment</CardTitle>
                    <CardDescription>
                        PAYMENTS_FAKE is enabled. Confirm to mark order #{payment.id} for {payment.product} as paid.
                    </CardDescription>
                </CardHeader>
                <CardContent className="grid gap-4">
                    <p className="text-3xl font-semibold tabular-nums">
                        {formatMoney(payment.amount_cents, payment.currency)}
                    </p>
                    <Form action={`/checkout/simulate/${payment.id}`} method="post">
                        {({ processing }) => (
                            <Button type="submit" variant="gold" className="w-full" disabled={processing}>
                                {processing ? 'Processing…' : 'Simulate successful payment'}
                            </Button>
                        )}
                    </Form>
                    <Form action={`/checkout/${payment.id}/cancellation`} method="post" className="text-center">
                        {({ processing }) => (
                            <button
                                type="submit"
                                disabled={processing}
                                className="text-sm text-primary hover:underline"
                                data-cancel-url={cancel_url}
                            >
                                Cancel and release coupon
                            </button>
                        )}
                    </Form>
                </CardContent>
            </Card>
        </AppLayout>
    );
}
