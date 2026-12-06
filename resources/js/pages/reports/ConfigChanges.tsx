import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface Change {
    id: number;
    action: string;
    entity: string;
    metadata: unknown;
    actor: string | null;
    created_at: string;
}

export default function ConfigChanges({ changes }: { changes: Change[] }) {
    return (
        <AppLayout title="Config changes" wide>
            <PageHeader
                eyebrow="Site reports"
                title="Configuration changes"
                description="Organisation, privacy, role, external tool and site role changes from the audit trail."
            />
            {changes.length === 0 ? (
                <EmptyState title="No configuration changes recorded" />
            ) : (
                <Table>
                    <thead>
                        <tr>
                            <Th>When</Th>
                            <Th>Change</Th>
                            <Th>Target</Th>
                            <Th>By</Th>
                            <Th>Details</Th>
                        </tr>
                    </thead>
                    <tbody>
                        {changes.map((change) => (
                            <tr key={change.id}>
                                <Td className="whitespace-nowrap">{formatDateTime(change.created_at)}</Td>
                                <Td className="font-mono text-xs">{change.action}</Td>
                                <Td>{change.entity}</Td>
                                <Td>{change.actor ?? 'System'}</Td>
                                <Td>
                                    <code className="block max-w-md truncate text-xs text-muted-foreground">
                                        {change.metadata ? JSON.stringify(change.metadata) : '—'}
                                    </code>
                                </Td>
                            </tr>
                        ))}
                    </tbody>
                </Table>
            )}
        </AppLayout>
    );
}
