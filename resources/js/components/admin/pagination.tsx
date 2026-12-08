import { Link } from '@inertiajs/react';

import { cn } from '@/lib/utils';

export interface PaginatorLink {
    url: string | null;
    label: string;
    active: boolean;
}

export interface Paginator<T> {
    data: T[];
    current_page: number;
    last_page: number;
    total: number;
    from: number | null;
    to: number | null;
    links: PaginatorLink[];
}

function decode(label: string) {
    return label.replace('&laquo;', '«').replace('&raquo;', '»');
}

export function Pagination({ paginator }: { paginator: Paginator<unknown> }) {
    if (paginator.last_page <= 1) return null;

    return (
        <nav aria-label="Pagination" className="mt-4 flex flex-wrap items-center justify-between gap-2 text-sm">
            <span className="text-muted-foreground">
                {paginator.from}–{paginator.to} of {paginator.total}
            </span>
            <div className="flex flex-wrap gap-1">
                {paginator.links.map((link, index) =>
                    link.url ? (
                        <Link
                            key={index}
                            href={link.url}
                            preserveScroll
                            aria-current={link.active ? 'page' : undefined}
                            className={cn(
                                'rounded-md border px-3 py-1',
                                link.active ? 'bg-primary text-primary-foreground' : 'bg-card hover:bg-muted',
                            )}
                        >
                            {decode(link.label)}
                        </Link>
                    ) : (
                        <span key={index} className="px-2 py-1 text-muted-foreground">
                            {decode(link.label)}
                        </span>
                    ),
                )}
            </div>
        </nav>
    );
}
