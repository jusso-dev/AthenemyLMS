import { Badge } from '@/components/ui/badge';
import { cn } from '@/lib/utils';

import type { AwardState, PlanStatus } from './types';

export function BadgeMedal({ src, name, className }: { src: string; name: string; className?: string }) {
    return (
        <img
            src={src}
            alt={`${name} badge`}
            width={96}
            height={96}
            loading="lazy"
            className={cn('h-24 w-24 shrink-0 rounded-full object-contain', className)}
        />
    );
}

const stateLabel: Record<AwardState, { label: string; variant: 'success' | 'warning' | 'destructive' }> = {
    valid: { label: 'Valid', variant: 'success' },
    expired: { label: 'Expired', variant: 'warning' },
    revoked: { label: 'Revoked', variant: 'destructive' },
};

export function AwardStateBadge({ state }: { state: AwardState }) {
    const { label, variant } = stateLabel[state];
    return <Badge variant={variant}>{label}</Badge>;
}

const planLabel: Record<PlanStatus, { label: string; variant: 'secondary' | 'warning' | 'default' | 'success' }> = {
    draft: { label: 'Draft', variant: 'secondary' },
    in_review: { label: 'In review', variant: 'warning' },
    active: { label: 'Active', variant: 'default' },
    complete: { label: 'Complete', variant: 'success' },
};

export function PlanStatusBadge({ status }: { status: PlanStatus }) {
    const { label, variant } = planLabel[status];
    return <Badge variant={variant}>{label}</Badge>;
}
