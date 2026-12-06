import { Link } from '@inertiajs/react';
import type { ComponentProps } from 'react';

import { cn } from '@/lib/utils';

const variants = {
    default: 'bg-primary text-primary-foreground hover:bg-primary-dark',
    gold: 'bg-gold text-navy hover:bg-[color-mix(in_oklch,var(--gold),black_8%)]',
    outline: 'border border-input bg-card text-foreground hover:border-foreground/40 hover:bg-paper-2',
    ghost: 'text-foreground hover:bg-muted',
    destructive:
        'bg-destructive text-destructive-foreground hover:bg-[color-mix(in_oklch,var(--destructive),black_10%)]',
    link: 'text-foreground underline decoration-border decoration-1 underline-offset-4 hover:decoration-foreground',
} as const;

const sizes = {
    default: 'h-11 px-4 sm:h-9',
    sm: 'h-10 px-3 text-[0.8125rem] sm:h-8',
    lg: 'h-12 px-5 text-[0.9375rem] sm:h-11',
    icon: 'h-11 w-11 px-0 sm:h-9 sm:w-9',
} as const;

export type ButtonVariant = keyof typeof variants;
export type ButtonSize = keyof typeof sizes;

export function buttonClass(variant: ButtonVariant = 'default', size: ButtonSize = 'default', className?: string) {
    return cn(
        'inline-flex items-center justify-center gap-2 rounded-md text-sm font-medium whitespace-nowrap transition-[color,background-color,border-color,transform] duration-150 ease-[cubic-bezier(0.16,1,0.3,1)] focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background focus-visible:outline-none active:translate-y-px disabled:pointer-events-none disabled:opacity-50 aria-busy:cursor-progress [&_svg]:size-4 [&_svg]:shrink-0',
        variants[variant],
        sizes[size],
        variant === 'link' && 'px-0 sm:h-auto',
        className,
    );
}

type ButtonProps = ComponentProps<'button'> & { variant?: ButtonVariant; size?: ButtonSize };

export function Button({ variant, size, className, type = 'button', ...props }: ButtonProps) {
    return <button type={type} className={buttonClass(variant, size, className)} {...props} />;
}

type LinkButtonProps = Omit<ComponentProps<typeof Link>, 'size'> & { variant?: ButtonVariant; size?: ButtonSize };

export function LinkButton({ variant, size, className, ...props }: LinkButtonProps) {
    return <Link className={buttonClass(variant, size, className)} {...props} />;
}
