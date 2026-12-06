import { Link } from '@inertiajs/react';

import { cn } from '@/lib/utils';

export function LogoMark({ className }: { className?: string }) {
    return (
        <img src="/athenemy-mark.svg" alt="" aria-hidden="true" className={cn('h-7 w-7 rounded-[0.4rem]', className)} />
    );
}

export function Logo({ className, onNavy = false }: { className?: string; onNavy?: boolean }) {
    return (
        <Link href="/" className={cn('inline-flex items-center gap-2', className)} aria-label="Athenemy home">
            <LogoMark />
            <span
                className={cn(
                    'font-serif text-[1.3125rem] leading-none font-medium tracking-[-0.01em]',
                    onNavy ? 'text-gold' : 'text-foreground',
                )}
            >
                Athenemy
            </span>
        </Link>
    );
}
