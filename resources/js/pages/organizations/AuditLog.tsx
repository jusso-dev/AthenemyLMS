import { Form } from '@inertiajs/react';
import { Download } from 'lucide-react';

import { Pagination, type Paginator } from '@/components/admin/pagination';
import { OrganizationShell } from '@/components/organizations/organization-shell';
import type { OrgRole, Organization } from '@/components/organizations/types';
import { Badge } from '@/components/ui/badge';
import { Button, buttonClass } from '@/components/ui/button';
import { Field, Input, Select } from '@/components/ui/form';
import { EmptyState, Table, Td, Th } from '@/components/ui/misc';
import { formatDateTime } from '@/lib/utils';

interface AuditEntry {
    id: number;
    action: string;
    entity_type: string;
    entity_id: string | null;
    severity: string;
    metadata: Record<string, unknown> | null;
    ip_address: string | null;
    created_at: string;
    actor: { id: number; name: string; email: string } | null;
}

interface Filters {
    action: string | null;
    actor: number | null;
    from: string | null;
    to: string | null;
}

interface Props {
    organization: Organization;
    logs: Paginator<AuditEntry>;
    actions: string[];
    actors: { id: number; name: string; email: string }[];
    filters: Filters;
    viewer_role: OrgRole | null;
}

export default function AuditLog({ organization, logs, actions, actors, filters, viewer_role }: Props) {
    const exportParams = new URLSearchParams({ organization: String(organization.id) });
    for (const [key, value] of Object.entries(filters)) {
        if (value !== null && value !== undefined && value !== '' && key !== 'organization')
            exportParams.set(key, String(value));
    }

    return (
        <OrganizationShell
            organization={organization}
            viewerRole={viewer_role}
            title="Audit log"
            description="Who changed what, and when. Filter by action, actor or date and export to CSV."
            actions={
                <a
                    href={`/dashboard/organization/audit/export?${exportParams}`}
                    className={buttonClass('outline', 'sm')}
                >
                    <Download className="h-4 w-4" aria-hidden="true" />
                    Export CSV
                </a>
            }
        >
            <Form
                action="/dashboard/organization/audit"
                method="get"
                className="mb-4 grid gap-3 rounded-lg border bg-card p-4 sm:grid-cols-2 lg:grid-cols-5 lg:items-end"
            >
                <input type="hidden" name="organization" value={organization.id} />
                <Field label="Action" htmlFor="action">
                    <Select id="action" name="action" defaultValue={filters.action ?? ''}>
                        <option value="">All actions</option>
                        {actions.map((action) => (
                            <option key={action} value={action}>
                                {action}
                            </option>
                        ))}
                    </Select>
                </Field>
                <Field label="Actor" htmlFor="actor">
                    <Select id="actor" name="actor" defaultValue={filters.actor ?? ''}>
                        <option value="">Anyone</option>
                        {actors.map((actor) => (
                            <option key={actor.id} value={actor.id}>
                                {actor.name}
                            </option>
                        ))}
                    </Select>
                </Field>
                <Field label="From" htmlFor="from">
                    <Input id="from" name="from" type="date" defaultValue={filters.from ?? ''} />
                </Field>
                <Field label="To" htmlFor="to">
                    <Input id="to" name="to" type="date" defaultValue={filters.to ?? ''} />
                </Field>
                <Button type="submit">Apply filters</Button>
            </Form>

            {logs.data.length === 0 ? (
                <EmptyState title="No audit events" description="Nothing matches these filters yet." />
            ) : (
                <Table>
                    <thead>
                        <tr>
                            <Th>When</Th>
                            <Th>Action</Th>
                            <Th>Actor</Th>
                            <Th>Entity</Th>
                            <Th>Details</Th>
                        </tr>
                    </thead>
                    <tbody>
                        {logs.data.map((entry) => (
                            <tr key={entry.id}>
                                <Td className="whitespace-nowrap">{formatDateTime(entry.created_at)}</Td>
                                <Td>
                                    <span className="font-mono text-xs">{entry.action}</span>
                                    {entry.severity !== 'info' ? (
                                        <Badge variant="warning" className="ml-2">
                                            {entry.severity}
                                        </Badge>
                                    ) : null}
                                </Td>
                                <Td>
                                    {entry.actor ? (
                                        entry.actor.name
                                    ) : (
                                        <span className="text-muted-foreground">System</span>
                                    )}
                                </Td>
                                <Td className="font-mono text-xs">
                                    {entry.entity_type}
                                    {entry.entity_id ? `#${entry.entity_id}` : ''}
                                </Td>
                                <Td>
                                    {entry.metadata ? (
                                        <details>
                                            <summary className="cursor-pointer text-xs text-primary">View</summary>
                                            <pre className="mt-1 max-w-md overflow-x-auto rounded bg-muted p-2 text-xs">
                                                {JSON.stringify(entry.metadata, null, 2)}
                                            </pre>
                                        </details>
                                    ) : null}
                                </Td>
                            </tr>
                        ))}
                    </tbody>
                </Table>
            )}
            <Pagination paginator={logs} />
        </OrganizationShell>
    );
}
