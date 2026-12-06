import type { ComponentProps, ReactNode } from 'react';

import { cn } from '@/lib/utils';

const control =
    'w-full rounded-md border border-input bg-card px-3 text-base text-foreground sm:text-sm transition-colors duration-150 placeholder:text-muted-foreground/80 hover:border-foreground/30 focus-visible:border-ring focus-visible:ring-2 focus-visible:ring-ring/25 focus-visible:outline-none disabled:cursor-not-allowed disabled:bg-muted disabled:opacity-70 aria-invalid:border-destructive aria-invalid:ring-destructive/20';

export function Input({ className, ...props }: ComponentProps<'input'>) {
    return <input className={cn(control, 'h-11 sm:h-9', className)} {...props} />;
}

export function Textarea({ className, ...props }: ComponentProps<'textarea'>) {
    return <textarea className={cn(control, 'min-h-24 py-2', className)} {...props} />;
}

export function Select({ className, ...props }: ComponentProps<'select'>) {
    return <select className={cn(control, 'h-11 sm:h-9', className)} {...props} />;
}

export function Label({ className, ...props }: ComponentProps<'label'>) {
    return <label className={cn('text-sm font-medium text-foreground', className)} {...props} />;
}

export function Checkbox({ label, className, ...props }: ComponentProps<'input'> & { label: ReactNode }) {
    return (
        <label className={cn('inline-flex min-h-11 items-center gap-2.5 text-sm sm:min-h-0 sm:gap-2', className)}>
            <input
                type="checkbox"
                className="h-5 w-5 shrink-0 rounded-sm border-input accent-[var(--primary)] sm:h-4 sm:w-4"
                {...props}
            />
            {label}
        </label>
    );
}

export function InputError({ message, className }: { message?: string; className?: string }) {
    if (!message) return null;
    return (
        <p role="alert" className={cn('text-sm text-destructive', className)}>
            {message}
        </p>
    );
}

export function Field({
    label,
    htmlFor,
    error,
    hint,
    children,
    className,
}: {
    label: ReactNode;
    htmlFor: string;
    error?: string;
    hint?: ReactNode;
    children: ReactNode;
    className?: string;
}) {
    return (
        <div className={cn('grid gap-1.5', className)}>
            <Label htmlFor={htmlFor}>{label}</Label>
            {children}
            {hint && !error ? <p className="text-xs text-muted-foreground">{hint}</p> : null}
            <InputError message={error} />
        </div>
    );
}
