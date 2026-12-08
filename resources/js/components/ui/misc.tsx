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
            className={cn('h-1.5 w-full overflow-hidden rounded-full bg-border', className)}
        >
            <div
                className="h-full rounded-full bg-gold transition-[width] duration-300 ease-[cubic-bezier(0.16,1,0.3,1)]"
                style={{ width: `${clamped}%` }}
            />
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
        <div className="flex flex-col items-center justify-center gap-2 rounded-lg border border-dashed px-6 py-12 text-center">
            {icon ? (
                <div className="mb-1 flex h-11 w-11 items-center justify-center rounded-full bg-paper-2 text-muted-foreground [&_svg]:h-5 [&_svg]:w-5">
                    {icon}
                </div>
            ) : null}
            <h3 className="font-serif text-base font-semibold">{title}</h3>
            {description ? <p className="max-w-sm text-sm text-muted-foreground">{description}</p> : null}
            {action ? <div className="mt-2">{action}</div> : null}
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
        <header className="mb-8 flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
            <div className="min-w-0">
                {eyebrow ? <p className="mb-2 text-sm text-muted-foreground">{eyebrow}</p> : null}
                <h1 className="font-serif text-[1.75rem] leading-[1.2] font-semibold sm:text-[2rem]">{title}</h1>
                {description ? (
                    <p className="mt-2 max-w-2xl text-[0.9375rem] text-muted-foreground">{description}</p>
                ) : null}
            </div>
            {actions ? <div className="flex flex-wrap gap-2 sm:shrink-0">{actions}</div> : null}
        </header>
    );
}

export function Stat({ label, value, hint }: { label: string; value: ReactNode; hint?: ReactNode }) {
    return (
        <div className="border-t border-foreground/80 pt-3">
            <div className="text-sm text-muted-foreground">{label}</div>
            <div className="mt-1 font-serif text-3xl leading-none font-semibold tabular-nums">{value}</div>
            {hint ? <div className="mt-2 text-xs text-muted-foreground">{hint}</div> : null}
        </div>
    );
}

export function Table({ className, 'aria-label': label, ...props }: ComponentProps<'table'>) {
    // Wide tables scroll horizontally; the wrapper must be focusable so keyboard users can scroll it...
    return (
        <div
            className="scroll-fade relative overflow-x-auto overscroll-x-contain rounded-lg border bg-card focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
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
            className={cn(
                'border-b bg-paper-2 px-3 py-2.5 text-xs font-medium whitespace-nowrap text-muted-foreground first:pl-4 last:pr-4 sm:px-4',
                className,
            )}
            {...props}
        />
    );
}

export function Td({ className, ...props }: ComponentProps<'td'>) {
    return (
        <td
            className={cn(
                'border-b px-3 py-3 align-top first:pl-4 last:pr-4 sm:px-4 [tr:last-child>&]:border-b-0',
                className,
            )}
            {...props}
        />
    );
}

/** A titled block separated by a hairline rule instead of a card frame. */
export function Section({
    title,
    titleId,
    actions,
    children,
    className,
}: {
    title: ReactNode;
    titleId?: string;
    actions?: ReactNode;
    children: ReactNode;
    className?: string;
}) {
    return (
        <section aria-labelledby={titleId} className={cn('border-t border-foreground/70 pt-4', className)}>
            <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
                <h2 id={titleId} className="font-serif text-lg font-semibold">
                    {title}
                </h2>
                {actions}
            </div>
            {children}
        </section>
    );
}
