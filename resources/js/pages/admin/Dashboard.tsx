import { AdminTabs } from '@/components/admin/admin-tabs';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { EmptyState, PageHeader, Stat } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDate, formatDateTime, formatMoney } from '@/lib/utils';
import type { Role } from '@/types';

interface Props {
    stats: {
        users: number;
        suspended_users: number;
        organizations: number;
        courses: number;
        published_courses: number;
        enrollments: number;
        paid_payments: number;
        revenue_cents: number;
    };
    audit_logs: {
        id: number;
        action: string;
        entity_type: string;
        entity_id: string | null;
        severity: string;
        organization_id: number | null;
        created_at: string;
        actor: { name: string; email: string } | null;
    }[];
    recent_users: { id: number; name: string; email: string; role: Role; created_at: string }[];
}

export default function AdminDashboard({ stats, audit_logs, recent_users }: Props) {
    return (
        <AppLayout title="Site admin">
            <PageHeader
                eyebrow="Platform"
                title="Site admin"
                description="Platform health, people and the latest audited changes."
            />
            <AdminTabs />
            <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                <Stat label="Users" value={stats.users} hint={`${stats.suspended_users} suspended`} />
                <Stat label="Organisations" value={stats.organizations} />
                <Stat label="Courses" value={stats.courses} hint={`${stats.published_courses} published`} />
                <Stat
                    label="Enrolments"
                    value={stats.enrollments}
                    hint={`${stats.paid_payments} paid orders · ${formatMoney(stats.revenue_cents)}`}
                />
            </div>
            <div className="mt-6 grid gap-6 lg:grid-cols-[2fr_1fr]">
                <Card>
                    <CardHeader>
                        <CardTitle>Recent audit events</CardTitle>
                    </CardHeader>
                    <CardContent className="grid gap-2">
                        {audit_logs.length === 0 ? (
                            <EmptyState title="Nothing recorded yet" />
                        ) : (
                            audit_logs.map((event) => (
                                <div
                                    key={event.id}
                                    className="flex items-start justify-between gap-3 rounded-md border p-3 text-sm"
                                >
                                    <div>
                                        <div className="font-mono text-xs font-medium">{event.action}</div>
                                        <div className="text-muted-foreground">
                                            {event.actor?.name ?? 'System'} · {event.entity_type}
                                            {event.entity_id ? `#${event.entity_id}` : ''}
                                            {event.organization_id ? ` · org #${event.organization_id}` : ' · platform'}
                                        </div>
                                    </div>
                                    <div className="flex flex-col items-end gap-1">
                                        <span className="text-xs whitespace-nowrap text-muted-foreground">
                                            {formatDateTime(event.created_at)}
                                        </span>
                                        {event.severity !== 'info' ? (
                                            <Badge variant="warning">{event.severity}</Badge>
                                        ) : null}
                                    </div>
                                </div>
                            ))
                        )}
                    </CardContent>
                </Card>
                <Card>
                    <CardHeader>
                        <CardTitle>Newest users</CardTitle>
                    </CardHeader>
                    <CardContent className="grid gap-2">
                        {recent_users.map((user) => (
                            <div
                                key={user.id}
                                className="flex items-center justify-between rounded-md border p-3 text-sm"
                            >
                                <div className="min-w-0">
                                    <div className="truncate font-medium">{user.name}</div>
                                    <div className="truncate text-xs text-muted-foreground">
                                        {user.email} · {formatDate(user.created_at)}
                                    </div>
                                </div>
                                <Badge variant={user.role === 'admin' ? 'gold' : 'outline'}>{user.role}</Badge>
                            </div>
                        ))}
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
