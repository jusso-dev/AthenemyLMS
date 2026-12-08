import { Link } from '@inertiajs/react';

import { LogFilters, Pager, type PageMeta } from '@/components/automations/log-controls';
import { eventLabel } from '@/components/automations/rule-form';
import { OrganizationSwitcher, StatusBadge, type ManagedOrganization } from '@/components/developer/shared';
import { PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface RunRow {
    id: number;
    rule_name: string | null;
    action_type: string | null;
    event_type: string | null;
    status: string;
    attempts: number;
    error: string | null;
    next_retry_at: string | null;
    created_at: string;
}

interface Props {
    organization: ManagedOrganization;
    organizations: ManagedOrganization[];
    runs: RunRow[];
    pagination: PageMeta;
    filters: { status: string | null; rule: number | null; from: string | null; to: string | null };
    rules: { id: number; name: string }[];
    statuses: string[];
}

export default function AutomationRuns({
    organization,
    organizations,
    runs,
    pagination,
    filters,
    rules,
    statuses,
}: Props) {
    const base = { organization: organization.id };

    return (
        <AppLayout title="Automation runs">
            <PageHeader
                eyebrow={organization.name}
                title="Automation runs"
                description="Every run with its status, attempts, and errors. Open a run to see its event, rule, and deliveries."
                actions={
                    <OrganizationSwitcher
                        organization={organization}
                        organizations={organizations}
                        path="/dashboard/automations/runs"
                    />
                }
            />
            <p className="mb-4 text-sm">
                <Link
                    href={`/dashboard/automations?organization=${organization.id}`}
                    className="text-primary hover:underline"
                >
                    ← Back to automations
                </Link>
            </p>

            <LogFilters
                path="/dashboard/automations/runs"
                base={base}
                filters={filters}
                selects={[
                    { name: 'status', label: 'Status', options: statuses.map((value) => ({ value, label: value })) },
                    {
                        name: 'rule',
                        label: 'Recipe',
                        options: rules.map((rule) => ({ value: String(rule.id), label: rule.name })),
                    },
                ]}
            />

            <div className="mt-4">
                {runs.length === 0 ? (
                    <p className="text-sm text-muted-foreground">No runs match these filters.</p>
                ) : (
                    <Table>
                        <thead>
                            <tr>
                                <Th>Run</Th>
                                <Th>Status</Th>
                                <Th>Attempts</Th>
                                <Th>Created</Th>
                            </tr>
                        </thead>
                        <tbody>
                            {runs.map((run) => (
                                <tr key={run.id}>
                                    <Td>
                                        <Link
                                            href={`/dashboard/automations/runs/${run.id}`}
                                            className="font-medium text-primary underline-offset-4 hover:underline"
                                        >
                                            #{run.id} · {run.rule_name ?? 'Deleted recipe'}
                                        </Link>
                                        <div className="text-xs text-muted-foreground">
                                            {run.event_type ? eventLabel(run.event_type) : '—'} →{' '}
                                            {run.action_type ?? '—'}
                                        </div>
                                    </Td>
                                    <Td>
                                        <StatusBadge status={run.status} />
                                        {run.error ? (
                                            <div className="mt-1 max-w-xs text-xs text-destructive">{run.error}</div>
                                        ) : null}
                                        {run.next_retry_at ? (
                                            <div className="text-xs text-muted-foreground">
                                                retry {formatDateTime(run.next_retry_at)}
                                            </div>
                                        ) : null}
                                    </Td>
                                    <Td className="tabular-nums">{run.attempts}</Td>
                                    <Td className="text-muted-foreground">{formatDateTime(run.created_at)}</Td>
                                </tr>
                            ))}
                        </tbody>
                    </Table>
                )}
                <Pager
                    path="/dashboard/automations/runs"
                    query={{ ...base, ...filters }}
                    meta={pagination}
                    label="Run history pages"
                />
            </div>
        </AppLayout>
    );
}
