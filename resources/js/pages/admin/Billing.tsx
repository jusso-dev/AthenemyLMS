import { Link } from '@inertiajs/react';
import { CreditCard } from 'lucide-react';

import { Badge } from '@/components/ui/badge';
import { buttonClass } from '@/components/ui/button';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDate, formatMoney } from '@/lib/utils';

type Status = 'pending' | 'paid' | 'failed' | 'refunded' | 'partially_refunded' | 'disputed';

interface Payment {
    id: number;
    amount_cents: number;
    discount_cents: number;
    refunded_amount_cents: number;
    currency: string;
    status: Status;
    created_at: string;
    course: { title: string; slug: string } | null;
}

const variants: Record<Status, 'success' | 'warning' | 'destructive' | 'secondary'> = {
    paid: 'success',
    pending: 'warning',
    failed: 'destructive',
    refunded: 'secondary',
    partially_refunded: 'secondary',
    disputed: 'destructive',
};

export default function Billing({ payments, has_customer }: { payments: Payment[]; has_customer: boolean }) {
    return (
        <AppLayout title="Billing">
            <PageHeader
                eyebrow="Account"
                title="Billing"
                description="Your course purchases and receipts."
                actions={
                    has_customer ? (
                        <a href="/billing/portal" className={buttonClass('outline')}>
                            <CreditCard className="h-4 w-4" aria-hidden="true" />
                            Manage payment methods
                        </a>
                    ) : null
                }
            />
            {payments.length === 0 ? (
                <EmptyState
                    title="No purchases yet"
                    description="Paid courses you buy will appear here with their receipts."
                    action={
                        <Link href="/courses" className={buttonClass('default', 'sm')}>
                            Browse courses
                        </Link>
                    }
                />
            ) : (
                <Table>
                    <thead>
                        <tr>
                            <Th>Date</Th>
                            <Th>Course</Th>
                            <Th className="text-right">Amount</Th>
                            <Th>Status</Th>
                        </tr>
                    </thead>
                    <tbody>
                        {payments.map((payment) => (
                            <tr key={payment.id}>
                                <Td className="whitespace-nowrap">{formatDate(payment.created_at)}</Td>
                                <Td>
                                    {payment.course ? (
                                        <Link href={`/courses/${payment.course.slug}`} className="hover:underline">
                                            {payment.course.title}
                                        </Link>
                                    ) : (
                                        <span className="text-muted-foreground">Bundle purchase</span>
                                    )}
                                </Td>
                                <Td className="text-right tabular-nums">
                                    {formatMoney(payment.amount_cents, payment.currency)}
                                    {payment.refunded_amount_cents > 0 ? (
                                        <div className="text-xs text-muted-foreground">
                                            −{formatMoney(payment.refunded_amount_cents, payment.currency)} refunded
                                        </div>
                                    ) : null}
                                </Td>
                                <Td>
                                    <Badge variant={variants[payment.status]} className="capitalize">
                                        {payment.status.replace('_', ' ')}
                                    </Badge>
                                </Td>
                            </tr>
                        ))}
                    </tbody>
                </Table>
            )}
        </AppLayout>
    );
}
