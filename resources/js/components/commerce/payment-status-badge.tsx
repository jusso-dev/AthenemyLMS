import { Badge } from '@/components/ui/badge';

export type PaymentStatus = 'pending' | 'paid' | 'failed' | 'refunded' | 'partially_refunded' | 'disputed';

const labels: Record<
    PaymentStatus,
    { label: string; variant: 'success' | 'warning' | 'destructive' | 'secondary' | 'outline' }
> = {
    pending: { label: 'Pending', variant: 'secondary' },
    paid: { label: 'Paid', variant: 'success' },
    failed: { label: 'Failed', variant: 'destructive' },
    refunded: { label: 'Refunded', variant: 'outline' },
    partially_refunded: { label: 'Partially refunded', variant: 'warning' },
    disputed: { label: 'Disputed', variant: 'destructive' },
};

export function PaymentStatusBadge({ status }: { status: PaymentStatus }) {
    const { label, variant } = labels[status];
    return <Badge variant={variant}>{label}</Badge>;
}
