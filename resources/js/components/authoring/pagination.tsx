import { Link } from '@inertiajs/react';

import { cn } from '@/lib/utils';

import type { PaginationLink } from './types';

function label(text: string) {
    return text.replace(/&laquo;|&raquo;/g, '').trim();
}

export function Pagination({ links }: { links: PaginationLink[] }) {
    if (links.length <= 3) return null;

    return (
        <nav aria-label="Pagination" className="mt-4 flex flex-wrap gap-1">
            {links.map((link, index) =>
                link.url ? (
                    <Link
                        key={index}
                        href={link.url}
                        preserveScroll
                        aria-current={link.active ? 'page' : undefined}
                        className={cn(
                            'rounded-md border px-3 py-1.5 text-sm hover:bg-muted',
                            link.active && 'border-primary bg-primary text-primary-foreground hover:bg-primary',
                        )}
                    >
                        {label(link.label)}
                    </Link>
                ) : (
                    <span
                        key={index}
                        aria-disabled="true"
                        className="cursor-not-allowed rounded-md border border-dashed px-3 py-1.5 text-sm text-muted-foreground"
                    >
                        {label(link.label)}
                    </span>
                ),
            )}
        </nav>
    );
}
