import type { ComponentProps } from 'react';

import { cn } from '@/lib/utils';

const variants = {
    default: 'bg-primary text-primary-foreground',
    secondary: 'bg-muted text-muted-foreground',
    gold: 'bg-accent text-accent-foreground ring-1 ring-gold/40',
    success: 'bg-emerald-100 text-emerald-800 dark:bg-emerald-950 dark:text-emerald-200',
    warning: 'bg-amber-100 text-amber-900 dark:bg-amber-950 dark:text-amber-200',
    destructive: 'bg-red-100 text-red-800 dark:bg-red-950 dark:text-red-200',
    outline: 'border text-foreground',
} as const;

export function Badge({
    variant = 'default',
    className,
    ...props
}: ComponentProps<'span'> & { variant?: keyof typeof variants }) {
    return (
        <span
            className={cn(
                'inline-flex items-center rounded-md px-2 py-0.5 text-xs font-medium',
                variants[variant],
                className,
            )}
            {...props}
        />
    );
}
