import type { ComponentProps } from 'react';

import { cn } from '@/lib/utils';

const variants = {
    default: 'bg-primary text-primary-foreground',
    secondary: 'bg-muted text-muted-foreground',
    gold: 'bg-accent text-accent-foreground',
    success: 'bg-success-soft text-success',
    warning: 'bg-warning-soft text-warning',
    destructive: 'bg-destructive-soft text-destructive',
    info: 'bg-info-soft text-info',
    outline: 'border text-muted-foreground',
} as const;

export function Badge({
    variant = 'default',
    className,
    ...props
}: ComponentProps<'span'> & { variant?: keyof typeof variants }) {
    return (
        <span
            className={cn(
                'inline-flex items-center gap-1 rounded-sm px-1.5 py-0.5 text-xs leading-4 font-medium whitespace-nowrap',
                variants[variant],
                className,
            )}
            {...props}
        />
    );
}
