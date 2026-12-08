import { Link, router } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { Button } from '@/components/ui/button';
import { Input, Label, Select } from '@/components/ui/form';

export interface PageMeta {
    page: number;
    per_page: number;
    total: number;
    last_page: number;
}

type Query = Record<string, string | number | null | undefined>;

function href(path: string, query: Query) {
    const params = new URLSearchParams();
    for (const [key, value] of Object.entries(query)) {
        if (value !== null && value !== undefined && value !== '') params.set(key, String(value));
    }
    const search = params.toString();
    return search ? `${path}?${search}` : path;
}

/** Previous/next pager for server-paginated logs; keeps the active filters in the URL. */
export function Pager({ path, query, meta, label }: { path: string; query: Query; meta: PageMeta; label: string }) {
    if (meta.last_page <= 1) {
        return <p className="mt-3 text-xs text-muted-foreground">{meta.total} total</p>;
    }
    const first = (meta.page - 1) * meta.per_page + 1;
    const last = Math.min(meta.page * meta.per_page, meta.total);

    return (
        <nav aria-label={label} className="mt-3 flex flex-wrap items-center justify-between gap-2 text-sm">
            <span className="text-muted-foreground">
                {first}–{last} of {meta.total} · page {meta.page} of {meta.last_page}
            </span>
            <div className="flex gap-2">
                {meta.page > 1 ? (
                    <Link
                        href={href(path, { ...query, page: meta.page - 1 })}
                        preserveScroll
                        className="rounded-md border bg-card px-3 py-1 hover:bg-muted"
                    >
                        Previous
                    </Link>
                ) : null}
                {meta.page < meta.last_page ? (
                    <Link
                        href={href(path, { ...query, page: meta.page + 1 })}
                        preserveScroll
                        className="rounded-md border bg-card px-3 py-1 hover:bg-muted"
                    >
                        Next
                    </Link>
                ) : null}
            </div>
        </nav>
    );
}

export interface FilterOption {
    value: string;
    label: string;
}

/** Status/date-range filter bar. Submitting reloads page 1 with the chosen filters. */
export function LogFilters({
    path,
    base,
    filters,
    selects,
    children,
}: {
    path: string;
    base: Query;
    filters: { from?: string | null; to?: string | null } & Record<string, unknown>;
    selects: { name: string; label: string; options: FilterOption[] }[];
    children?: ReactNode;
}) {
    const id = path.replace(/\W+/g, '-');

    return (
        <form
            className="flex flex-wrap items-end gap-3"
            onSubmit={(event) => {
                event.preventDefault();
                const data = new FormData(event.currentTarget);
                const query: Query = { ...base };
                for (const [key, value] of data.entries()) {
                    if (typeof value === 'string') query[key] = value;
                }
                router.get(href(path, query), {}, { preserveScroll: true });
            }}
        >
            {selects.map((select) => (
                <div key={select.name} className="grid gap-1">
                    <Label htmlFor={`${id}-${select.name}`}>{select.label}</Label>
                    <Select
                        id={`${id}-${select.name}`}
                        name={select.name}
                        defaultValue={filters[select.name] == null ? '' : String(filters[select.name])}
                    >
                        <option value="">All</option>
                        {select.options.map((option) => (
                            <option key={option.value} value={option.value}>
                                {option.label}
                            </option>
                        ))}
                    </Select>
                </div>
            ))}
            <div className="grid gap-1">
                <Label htmlFor={`${id}-from`}>From</Label>
                <Input id={`${id}-from`} name="from" type="date" defaultValue={filters.from ?? ''} />
            </div>
            <div className="grid gap-1">
                <Label htmlFor={`${id}-to`}>To</Label>
                <Input id={`${id}-to`} name="to" type="date" defaultValue={filters.to ?? ''} />
            </div>
            {children}
            <Button type="submit" variant="outline">
                Apply filters
            </Button>
            <Link
                href={href(path, base)}
                className="self-center text-sm text-primary underline-offset-4 hover:underline"
            >
                Clear
            </Link>
        </form>
    );
}
