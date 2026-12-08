import { Link } from '@inertiajs/react';

import { cn } from '@/lib/utils';

export interface PaginationLink {
    url: string | null;
    label: string;
    active: boolean;
}

function decode(label: string) {
    return label.replace('&laquo;', '«').replace('&raquo;', '»');
}

export function Pagination({ links }: { links: PaginationLink[] }) {
    if (links.length <= 3) return null;

    return (
        <nav aria-label="Pagination" className="mt-8 flex flex-wrap items-center justify-center gap-1">
            {links.map((link, index) =>
                link.url ? (
                    <Link
                        key={index}
                        href={link.url}
                        preserveScroll
                        aria-current={link.active ? 'page' : undefined}
                        className={cn(
                            'inline-flex h-9 min-w-9 items-center justify-center rounded-md border px-3 text-sm focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none',
                            link.active
                                ? 'border-primary bg-primary text-primary-foreground'
                                : 'bg-card hover:bg-muted',
                        )}
                    >
                        {decode(link.label)}
                    </Link>
                ) : (
                    <span
                        key={index}
                        className="inline-flex h-9 min-w-9 items-center justify-center px-3 text-sm text-muted-foreground"
                        aria-hidden="true"
                    >
                        {decode(link.label)}
                    </span>
                ),
            )}
        </nav>
    );
}
