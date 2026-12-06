import { Form, Link } from '@inertiajs/react';
import { FlaskConical } from 'lucide-react';

import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import AppLayout from '@/layouts/app-layout';
import { formatMoney } from '@/lib/utils';

interface Props {
    subscription: { id: number; plan: string; price_cents: number; currency: string; interval: string };
}

export default function SimulatedSubscription({ subscription }: Props) {
    return (
        <AppLayout title="Simulated subscription">
            <Card className="mx-auto max-w-xl">
                <CardHeader>
                    <div className="flex items-center gap-2 text-sm font-medium text-warning">
                        <FlaskConical className="h-4 w-4" aria-hidden="true" />
                        Development only — no real money moves
                    </div>
                    <CardTitle className="font-serif text-xl font-semibold">Simulated subscription</CardTitle>
                    <CardDescription>
                        PAYMENTS_FAKE is enabled. Confirm to start {subscription.plan} as if Stripe charged the first
                        invoice.
                    </CardDescription>
                </CardHeader>
                <CardContent className="grid gap-4">
                    <p className="text-3xl font-semibold tabular-nums">
                        {formatMoney(subscription.price_cents, subscription.currency)} / {subscription.interval}
                    </p>
                    <Form action={`/subscriptions/simulate/${subscription.id}`} method="post">
                        {({ processing }) => (
                            <Button type="submit" variant="gold" className="w-full" disabled={processing}>
                                {processing ? 'Processing…' : 'Simulate successful subscription'}
                            </Button>
                        )}
                    </Form>
                    <Link href="/dashboard/billing" className="text-center text-sm text-primary hover:underline">
                        Cancel
                    </Link>
                </CardContent>
            </Card>
        </AppLayout>
    );
}
