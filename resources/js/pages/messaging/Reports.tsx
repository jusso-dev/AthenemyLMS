import { Link } from '@inertiajs/react';

import { Badge } from '@/components/ui/badge';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface Report {
    id: number;
    conversation_id: number;
    reason: string;
    status: 'open' | 'resolved';
    created_at: string;
    reporter: { name: string; email: string };
    reported_user: { name: string; email: string } | null;
}

export default function MessageReports({ reports }: { reports: Report[] }) {
    return (
        <AppLayout title="Reported conversations">
            <PageHeader
                eyebrow="Site admin"
                title="Reported conversations"
                description="Conversations participants flagged for review. Opening one is recorded in the audit log."
            />
            {reports.length === 0 ? (
                <EmptyState title="No reports" description="Nobody has reported a conversation." />
            ) : (
                <Table>
                    <thead>
                        <tr>
                            <Th>Reported</Th>
                            <Th>By</Th>
                            <Th>About</Th>
                            <Th>Reason</Th>
                            <Th>Status</Th>
                        </tr>
                    </thead>
                    <tbody>
                        {reports.map((report) => (
                            <tr key={report.id}>
                                <Td>
                                    <Link
                                        href={`/dashboard/admin/message-reports/${report.id}`}
                                        className="font-medium text-primary hover:underline"
                                    >
                                        {formatDateTime(report.created_at)}
                                    </Link>
                                </Td>
                                <Td>{report.reporter.name}</Td>
                                <Td>{report.reported_user?.name ?? '—'}</Td>
                                <Td className="max-w-sm truncate">{report.reason}</Td>
                                <Td>
                                    <Badge variant={report.status === 'open' ? 'warning' : 'success'}>
                                        {report.status}
                                    </Badge>
                                </Td>
                            </tr>
                        ))}
                    </tbody>
                </Table>
            )}
        </AppLayout>
    );
}
