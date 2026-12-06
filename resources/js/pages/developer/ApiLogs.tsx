import { Link } from '@inertiajs/react';

import { LogFilters, Pager, type PageMeta } from '@/components/automations/log-controls';
import { OrganizationSwitcher, type ManagedOrganization } from '@/components/developer/shared';
import { Badge } from '@/components/ui/badge';
import { PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface LogRow {
    id: number;
    api_key_id: number | null;
    key_name: string | null;
    key_prefix: string | null;
    method: string;
    path: string;
    status: number;
    duration_ms: number;
    request_id: string | null;
    idempotent_replay: boolean;
    created_at: string;
}

interface Props {
    organization: ManagedOrganization;
    organizations: ManagedOrganization[];
    logs: LogRow[];
    keys: { id: number; name: string; key_prefix: string }[];
    pagination: PageMeta;
    filters: { status: string | null; key: number | null; from: string | null; to: string | null };
    retention_days: number;
}

function statusVariant(status: number) {
    if (status >= 500) return 'destructive' as const;
    if (status >= 400) return 'warning' as const;
    return 'success' as const;
}

export default function ApiLogs({
    organization,
    organizations,
    logs,
    keys,
    pagination,
    filters,
    retention_days,
}: Props) {
    const base = { organization: organization.id };

    return (
        <AppLayout title="API request logs">
            <PageHeader
                eyebrow={organization.name}
                title="API request logs"
                description={`Every request made with this organisation's API keys. Bodies are never stored; logs are kept for ${retention_days} days.`}
                actions={
                    <OrganizationSwitcher
                        organization={organization}
                        organizations={organizations}
                        path="/dashboard/developer/api-logs"
                    />
                }
            />
            <p className="mb-4 text-sm">
                <Link
                    href={`/dashboard/developer?organization=${organization.id}`}
                    className="text-primary hover:underline"
                >
                    ← Back to developer settings
                </Link>
            </p>

            <LogFilters
                path="/dashboard/developer/api-logs"
                base={base}
                filters={filters}
                selects={[
                    {
                        name: 'status',
                        label: 'Status',
                        options: [
                            { value: 'success', label: 'Success (< 400)' },
                            { value: 'client_error', label: 'Client error (4xx)' },
                            { value: 'server_error', label: 'Server error (5xx)' },
                        ],
                    },
                    {
                        name: 'key',
                        label: 'API key',
                        options: keys.map((key) => ({
                            value: String(key.id),
                            label: `${key.name} (${key.key_prefix}…)`,
                        })),
                    },
                ]}
            />

            <div className="mt-4">
                {logs.length === 0 ? (
                    <p className="text-sm text-muted-foreground">No API requests match these filters.</p>
                ) : (
                    <Table>
                        <thead>
                            <tr>
                                <Th>Request</Th>
                                <Th>Status</Th>
                                <Th>Duration</Th>
                                <Th>Key</Th>
                                <Th>Time</Th>
                            </tr>
                        </thead>
                        <tbody>
                            {logs.map((log) => (
                                <tr key={log.id}>
                                    <Td>
                                        <code className="text-xs">
                                            {log.method} {log.path}
                                        </code>
                                        {log.request_id ? (
                                            <div className="text-xs text-muted-foreground">req {log.request_id}</div>
                                        ) : null}
                                    </Td>
                                    <Td>
                                        <Badge variant={statusVariant(log.status)}>{log.status}</Badge>
                                        {log.idempotent_replay ? (
                                            <div className="text-xs text-muted-foreground">idempotent replay</div>
                                        ) : null}
                                    </Td>
                                    <Td className="tabular-nums">{log.duration_ms} ms</Td>
                                    <Td className="text-xs">
                                        {log.key_name ?? 'Deleted key'}
                                        {log.key_prefix ? (
                                            <div className="text-muted-foreground">{log.key_prefix}…</div>
                                        ) : null}
                                    </Td>
                                    <Td className="text-muted-foreground">{formatDateTime(log.created_at)}</Td>
                                </tr>
                            ))}
                        </tbody>
                    </Table>
                )}
                <Pager
                    path="/dashboard/developer/api-logs"
                    query={{ ...base, ...filters }}
                    meta={pagination}
                    label="API log pages"
                />
            </div>
        </AppLayout>
    );
}
