import { Link } from '@inertiajs/react';
import { useEffect, useRef, type ReactNode } from 'react';

import { cn } from '@/lib/utils';

export interface TabNavItem {
    href: string;
    label: ReactNode;
    active: boolean;
    icon?: ReactNode;
}

/**
 * Underlined section tabs. On narrow screens the strip scrolls sideways, bleeds to the
 * screen edge, fades where more tabs are hidden, and keeps the current tab in view.
 */
export function TabNav({ label, items, className }: { label: string; items: TabNavItem[]; className?: string }) {
    const ref = useRef<HTMLElement>(null);

    useEffect(() => {
        const nav = ref.current;
        const current = nav?.querySelector<HTMLElement>('[aria-current="page"]');
        if (!nav || !current) return;
        const left = current.offsetLeft - nav.offsetLeft;
        if (left < nav.scrollLeft || left + current.offsetWidth > nav.scrollLeft + nav.clientWidth) {
            nav.scrollLeft = left - 16;
        }
    }, [items]);

    return (
        <nav
            ref={ref}
            aria-label={label}
            className={cn(
                'tab-scroll relative -mx-4 flex gap-1 overflow-x-auto border-b px-4 sm:mx-0 sm:px-0',
                className,
            )}
        >
            {items.map((item) => (
                <Link
                    key={item.href}
                    href={item.href}
                    aria-current={item.active ? 'page' : undefined}
                    className={cn(
                        '-mb-px flex shrink-0 items-center gap-2 border-b-2 px-3 py-2.5 text-sm font-medium whitespace-nowrap transition-colors focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none [&_svg]:h-4 [&_svg]:w-4',
                        item.active
                            ? 'border-gold text-foreground'
                            : 'border-transparent text-muted-foreground hover:text-foreground',
                    )}
                >
                    {item.icon}
                    {item.label}
                </Link>
            ))}
        </nav>
    );
}
