import type { ComponentProps, ReactNode } from 'react';

import { cn } from '@/lib/utils';

export function Progress({ value, className, label }: { value: number; className?: string; label?: string }) {
    const clamped = Math.max(0, Math.min(100, value));
    return (
        <div
            role="progressbar"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={clamped}
            aria-label={label ?? 'Progress'}
            className={cn('h-2 w-full overflow-hidden rounded-full bg-muted', className)}
        >
            <div className="h-full rounded-full bg-gold transition-all" style={{ width: `${clamped}%` }} />
        </div>
    );
}

export function EmptyState({
    title,
    description,
    action,
    icon,
}: {
    title: string;
    description?: ReactNode;
    action?: ReactNode;
    icon?: ReactNode;
}) {
    return (
        <div className="flex flex-col items-center justify-center gap-3 rounded-lg border border-dashed bg-card px-6 py-12 text-center">
            {icon ? <div className="text-muted-foreground">{icon}</div> : null}
            <h3 className="text-base font-semibold">{title}</h3>
            {description ? <p className="max-w-md text-sm text-muted-foreground">{description}</p> : null}
            {action}
        </div>
    );
}

export function PageHeader({
    title,
    description,
    actions,
    eyebrow,
}: {
    title: ReactNode;
    description?: ReactNode;
    actions?: ReactNode;
    eyebrow?: ReactNode;
}) {
    return (
        <div className="mb-6 flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
            <div className="min-w-0">
                {eyebrow ? (
                    <div className="mb-1 text-xs font-medium tracking-wide text-muted-foreground uppercase">
                        {eyebrow}
                    </div>
                ) : null}
                <h1 className="font-serif text-2xl font-semibold tracking-tight sm:text-3xl">{title}</h1>
                {description ? <p className="mt-1 text-sm text-muted-foreground">{description}</p> : null}
            </div>
            {actions ? <div className="flex flex-wrap gap-2">{actions}</div> : null}
        </div>
    );
}

export function Stat({ label, value, hint }: { label: string; value: ReactNode; hint?: ReactNode }) {
    return (
        <div className="rounded-lg border bg-card p-5">
            <div className="text-sm text-muted-foreground">{label}</div>
            <div className="mt-1 text-2xl font-semibold tabular-nums">{value}</div>
            {hint ? <div className="mt-1 text-xs text-muted-foreground">{hint}</div> : null}
        </div>
    );
}

export function Table({ className, 'aria-label': label, ...props }: ComponentProps<'table'>) {
    // Wide tables scroll horizontally; the wrapper must be focusable so keyboard users can scroll it...
    return (
        <div
            className="overflow-x-auto rounded-lg border bg-card focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
            tabIndex={0}
            role="region"
            aria-label={label ?? 'Table'}
        >
            <table className={cn('w-full text-left text-sm', className)} aria-label={label} {...props} />
        </div>
    );
}

export function Th({ className, ...props }: ComponentProps<'th'>) {
    return (
        <th
            className={cn('border-b bg-muted/50 px-4 py-2.5 font-medium text-muted-foreground', className)}
            {...props}
        />
    );
}

export function Td({ className, ...props }: ComponentProps<'td'>) {
    return <td className={cn('border-b px-4 py-3 align-top', className)} {...props} />;
}
