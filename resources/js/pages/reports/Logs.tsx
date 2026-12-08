import { router } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import { Badge } from '@/components/ui/badge';
import { Button, LinkButton } from '@/components/ui/button';
import { Checkbox, Field, Input, Select } from '@/components/ui/form';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { usePollWhile } from '@/lib/use-poll-while';
import { formatDateTime } from '@/lib/utils';

interface Entry {
    source: 'learning' | 'audit' | 'request';
    id: number;
    action: string;
    user_id: number | null;
    user_name: string | null;
    course_id: number | null;
    detail: string | null;
    created_at: string;
}

interface Filters {
    source: string | null;
    user: number | null;
    course: number | null;
    action: string | null;
    from: string | null;
    to: string | null;
    page: number;
    live: boolean;
}

interface Props {
    entries: Entry[];
    filters: Filters;
    pagination: { page: number; per_page: number; total: number; last_page: number };
}

const sourceVariant = { learning: 'gold', audit: 'default', request: 'secondary' } as const;

export default function SiteLogs({ entries, filters, pagination }: Props) {
    const [form, setForm] = useState({
        source: filters.source ?? '',
        user: filters.user?.toString() ?? '',
        course: filters.course?.toString() ?? '',
        action: filters.action ?? '',
        from: filters.from ?? '',
        to: filters.to ?? '',
        live: filters.live,
    });
    usePollWhile(filters.live, 5000, { only: ['entries', 'pagination'] });

    function query(page = 1) {
        const values: Record<string, string> = {};
        for (const [key, value] of Object.entries(form)) {
            if (key === 'live') {
                if (value) values.live = '1';
            } else if (value) {
                values[key] = String(value);
            }
        }
        if (page > 1) values.page = String(page);
        return values;
    }

    function submit(event: FormEvent) {
        event.preventDefault();
        router.get('/dashboard/admin/logs', query(), { preserveState: true });
    }

    return (
        <AppLayout title="Site logs" wide>
            <PageHeader
                eyebrow="Site admin"
                title="Logs"
                description="Learning events, the audit trail and page requests in one stream. Live mode shows the last five minutes and refreshes itself."
                actions={
                    <>
                        <LinkButton href="/dashboard/admin/reports/active-users" variant="outline">
                            Active users
                        </LinkButton>
                        <LinkButton href="/dashboard/admin/reports/config-changes" variant="outline">
                            Config changes
                        </LinkButton>
                    </>
                }
            />
            <form
                onSubmit={submit}
                className="mb-6 grid gap-3 rounded-lg border bg-card p-4 sm:grid-cols-3 lg:grid-cols-7 lg:items-end"
            >
                <Field label="Source" htmlFor="log-source">
                    <Select
                        id="log-source"
                        value={form.source}
                        onChange={(event) => setForm({ ...form, source: event.target.value })}
                    >
                        <option value="">All</option>
                        <option value="learning">Learning events</option>
                        <option value="audit">Audit</option>
                        <option value="request">Requests</option>
                    </Select>
                </Field>
                <Field label="Action contains" htmlFor="log-action">
                    <Input
                        id="log-action"
                        value={form.action}
                        onChange={(event) => setForm({ ...form, action: event.target.value })}
                        maxLength={100}
                    />
                </Field>
                <Field label="User ID" htmlFor="log-user">
                    <Input
                        id="log-user"
                        inputMode="numeric"
                        value={form.user}
                        onChange={(event) => setForm({ ...form, user: event.target.value })}
                    />
                </Field>
                <Field label="Course ID" htmlFor="log-course">
                    <Input
                        id="log-course"
                        inputMode="numeric"
                        value={form.course}
                        onChange={(event) => setForm({ ...form, course: event.target.value })}
                    />
                </Field>
                <Field label="From" htmlFor="log-from">
                    <Input
                        id="log-from"
                        type="date"
                        value={form.from}
                        onChange={(event) => setForm({ ...form, from: event.target.value })}
                    />
                </Field>
                <Field label="To" htmlFor="log-to">
                    <Input
                        id="log-to"
                        type="date"
                        value={form.to}
                        onChange={(event) => setForm({ ...form, to: event.target.value })}
                    />
                </Field>
                <div className="flex flex-col gap-2">
                    <Checkbox
                        label="Live (last 5 min)"
                        checked={form.live}
                        onChange={(event) => setForm({ ...form, live: event.target.checked })}
                    />
                    <Button type="submit">Filter</Button>
                </div>
            </form>
            <p className="mb-2 text-sm text-muted-foreground" aria-live="polite">
                {pagination.total} entries{filters.live ? ' in the last 5 minutes' : ''}
            </p>
            {entries.length === 0 ? (
                <EmptyState title="No log entries" description="Nothing matches these filters." />
            ) : (
                <Table>
                    <thead>
                        <tr>
                            <Th>When</Th>
                            <Th>Source</Th>
                            <Th>Action</Th>
                            <Th>User</Th>
                            <Th>Detail</Th>
                        </tr>
                    </thead>
                    <tbody>
                        {entries.map((entry) => (
                            <tr key={`${entry.source}-${entry.id}`}>
                                <Td className="whitespace-nowrap">{formatDateTime(entry.created_at)}</Td>
                                <Td>
                                    <Badge variant={sourceVariant[entry.source]}>{entry.source}</Badge>
                                </Td>
                                <Td className="font-mono text-xs">{entry.action}</Td>
                                <Td>{entry.user_name ?? '—'}</Td>
                                <Td className="text-muted-foreground">{entry.detail ?? '—'}</Td>
                            </tr>
                        ))}
                    </tbody>
                </Table>
            )}
            {pagination.last_page > 1 ? (
                <nav aria-label="Log pages" className="mt-4 flex items-center justify-between text-sm">
                    <Button
                        variant="outline"
                        size="sm"
                        disabled={pagination.page <= 1}
                        onClick={() =>
                            router.get('/dashboard/admin/logs', query(pagination.page - 1), { preserveState: true })
                        }
                    >
                        Previous
                    </Button>
                    <span>
                        Page {pagination.page} of {pagination.last_page}
                    </span>
                    <Button
                        variant="outline"
                        size="sm"
                        disabled={pagination.page >= pagination.last_page}
                        onClick={() =>
                            router.get('/dashboard/admin/logs', query(pagination.page + 1), { preserveState: true })
                        }
                    >
                        Next
                    </Button>
                </nav>
            ) : null}
        </AppLayout>
    );
}
