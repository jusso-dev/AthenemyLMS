import { Link } from '@inertiajs/react';

import { LogFilters, Pager, type PageMeta } from '@/components/automations/log-controls';
import { OrganizationSwitcher, StatusBadge, type ManagedOrganization } from '@/components/developer/shared';
import { PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface NotificationRow {
    id: number;
    channel: string;
    recipient: string;
    template: string;
    subject: string | null;
    status: string;
    error: string | null;
    automation_run_id: number | null;
    read_at: string | null;
    sent_at: string | null;
    created_at: string;
}

interface Props {
    organization: ManagedOrganization;
    organizations: ManagedOrganization[];
    notifications: NotificationRow[];
    pagination: PageMeta;
    filters: { status: string | null; channel: string | null; from: string | null; to: string | null };
}

export default function NotificationLog({ organization, organizations, notifications, pagination, filters }: Props) {
    const base = { organization: organization.id };

    return (
        <AppLayout title="Notification log">
            <PageHeader
                eyebrow={organization.name}
                title="Notification log"
                description="Every email and in-app notification automations sent, with delivery status."
                actions={
                    <OrganizationSwitcher
                        organization={organization}
                        organizations={organizations}
                        path="/dashboard/automations/notifications"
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
                path="/dashboard/automations/notifications"
                base={base}
                filters={filters}
                selects={[
                    {
                        name: 'status',
                        label: 'Status',
                        options: ['pending', 'sent', 'failed'].map((value) => ({ value, label: value })),
                    },
                    {
                        name: 'channel',
                        label: 'Channel',
                        options: [
                            { value: 'email', label: 'Email' },
                            { value: 'in_app', label: 'In-app' },
                        ],
                    },
                ]}
            />

            <div className="mt-4">
                {notifications.length === 0 ? (
                    <p className="text-sm text-muted-foreground">No notifications match these filters.</p>
                ) : (
                    <Table>
                        <thead>
                            <tr>
                                <Th>Notification</Th>
                                <Th>Recipient</Th>
                                <Th>Status</Th>
                                <Th>Sent</Th>
                            </tr>
                        </thead>
                        <tbody>
                            {notifications.map((notification) => (
                                <tr key={notification.id}>
                                    <Td>
                                        <div className="font-medium">
                                            {notification.subject ?? notification.template}
                                        </div>
                                        <div className="text-xs text-muted-foreground">
                                            {notification.channel === 'in_app' ? 'In-app' : 'Email'} ·{' '}
                                            {notification.template}
                                            {notification.automation_run_id ? (
                                                <>
                                                    {' · '}
                                                    <Link
                                                        href={`/dashboard/automations/runs/${notification.automation_run_id}`}
                                                        className="text-primary hover:underline"
                                                    >
                                                        run #{notification.automation_run_id}
                                                    </Link>
                                                </>
                                            ) : null}
                                        </div>
                                    </Td>
                                    <Td className="text-xs break-all">{notification.recipient}</Td>
                                    <Td>
                                        <StatusBadge status={notification.status} />
                                        {notification.channel === 'in_app' ? (
                                            <div className="text-xs text-muted-foreground">
                                                {notification.read_at ? 'read' : 'unread'}
                                            </div>
                                        ) : null}
                                        {notification.error ? (
                                            <div className="text-xs text-destructive">{notification.error}</div>
                                        ) : null}
                                    </Td>
                                    <Td className="text-muted-foreground">{formatDateTime(notification.sent_at)}</Td>
                                </tr>
                            ))}
                        </tbody>
                    </Table>
                )}
                <Pager
                    path="/dashboard/automations/notifications"
                    query={{ ...base, ...filters }}
                    meta={pagination}
                    label="Notification log pages"
                />
            </div>
        </AppLayout>
    );
}
