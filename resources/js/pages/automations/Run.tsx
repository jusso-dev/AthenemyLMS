import { Form, Link } from '@inertiajs/react';

import { eventLabel } from '@/components/automations/rule-form';
import { StatusBadge } from '@/components/developer/shared';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface Props {
    run: {
        id: number;
        organization_id: number;
        status: string;
        attempts: number;
        max_attempts: number;
        error: string | null;
        metadata: Record<string, unknown> | null;
        next_retry_at: string | null;
        finished_at: string | null;
        created_at: string;
        updated_at: string;
    };
    rule: {
        id: number;
        name: string;
        event_type: string;
        action_type: string;
        enabled: boolean;
        config: Record<string, unknown>;
    } | null;
    event: {
        id: number;
        type: string;
        user_id: number | null;
        course_id: number | null;
        payload: Record<string, unknown>;
        idempotency_key: string | null;
        created_at: string;
        dispatched_at: string | null;
    } | null;
    notifications: {
        id: number;
        channel: string;
        recipient: string;
        template: string;
        subject: string | null;
        status: string;
        error: string | null;
        sent_at: string | null;
        read_at: string | null;
    }[];
    webhook_deliveries: {
        id: number;
        webhook_endpoint_id: number;
        event_type: string;
        status: string;
        status_code: number | null;
        attempts: number;
    }[];
}

function Json({ value, label }: { value: unknown; label: string }) {
    return (
        <pre aria-label={label} className="max-h-80 overflow-auto rounded-md bg-muted p-3 text-xs leading-relaxed">
            {JSON.stringify(value, null, 2)}
        </pre>
    );
}

export default function AutomationRun({ run, rule, event, notifications, webhook_deliveries }: Props) {
    return (
        <AppLayout title={`Run #${run.id}`}>
            <PageHeader
                eyebrow="Automation run"
                title={`Run #${run.id}`}
                description={
                    rule ? `${rule.name} — ${eventLabel(rule.event_type)} → ${rule.action_type}` : 'Recipe deleted'
                }
                actions={
                    run.status === 'running' ? null : (
                        <Form
                            action={`/dashboard/automations/runs/${run.id}/replay`}
                            method="post"
                            className="flex items-center gap-3"
                        >
                            {({ processing }) => (
                                <>
                                    {run.status === 'succeeded' ? (
                                        <label className="inline-flex items-center gap-1 text-sm text-muted-foreground">
                                            <input type="checkbox" name="force" value="1" className="h-3.5 w-3.5" />{' '}
                                            Force (send again)
                                        </label>
                                    ) : null}
                                    <Button type="submit" variant="outline" disabled={processing}>
                                        Replay run
                                    </Button>
                                </>
                            )}
                        </Form>
                    )
                }
            />
            <p className="mb-4 text-sm">
                <Link
                    href={`/dashboard/automations/runs?organization=${run.organization_id}`}
                    className="text-primary hover:underline"
                >
                    ← All runs
                </Link>
            </p>

            <div className="grid gap-6 lg:grid-cols-2">
                <Card>
                    <CardHeader>
                        <CardTitle>Status</CardTitle>
                    </CardHeader>
                    <CardContent>
                        <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
                            <dt className="text-muted-foreground">Status</dt>
                            <dd>
                                <StatusBadge status={run.status} />
                            </dd>
                            <dt className="text-muted-foreground">Attempts</dt>
                            <dd className="tabular-nums">
                                {run.attempts} of {run.max_attempts}
                            </dd>
                            <dt className="text-muted-foreground">Created</dt>
                            <dd>{formatDateTime(run.created_at)}</dd>
                            <dt className="text-muted-foreground">Finished</dt>
                            <dd>{run.finished_at ? formatDateTime(run.finished_at) : '—'}</dd>
                            {run.next_retry_at ? (
                                <>
                                    <dt className="text-muted-foreground">Next retry</dt>
                                    <dd>{formatDateTime(run.next_retry_at)}</dd>
                                </>
                            ) : null}
                            <dt className="text-muted-foreground">Error</dt>
                            <dd className={run.error ? 'text-destructive' : ''}>{run.error ?? 'None'}</dd>
                        </dl>
                        {run.metadata ? (
                            <div className="mt-4">
                                <h3 className="mb-1 text-sm font-medium">Result metadata</h3>
                                <Json value={run.metadata} label="Run metadata" />
                            </div>
                        ) : null}
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>Rule</CardTitle>
                    </CardHeader>
                    <CardContent>
                        {rule ? (
                            <>
                                <p className="text-sm">
                                    <strong>{rule.name}</strong> ({rule.enabled ? 'enabled' : 'paused'})
                                </p>
                                <Json value={rule.config} label="Rule configuration" />
                            </>
                        ) : (
                            <p className="text-sm text-muted-foreground">This recipe was deleted.</p>
                        )}
                    </CardContent>
                </Card>

                <Card className="lg:col-span-2">
                    <CardHeader>
                        <CardTitle>Triggering event</CardTitle>
                    </CardHeader>
                    <CardContent>
                        {event ? (
                            <>
                                <p className="mb-2 text-sm">
                                    <code>{event.type}</code> #{event.id} · recorded {formatDateTime(event.created_at)}
                                    {event.idempotency_key ? (
                                        <span className="text-muted-foreground"> · key {event.idempotency_key}</span>
                                    ) : null}
                                </p>
                                <Json value={event.payload} label="Event payload" />
                            </>
                        ) : (
                            <p className="text-sm text-muted-foreground">The event no longer exists.</p>
                        )}
                    </CardContent>
                </Card>

                <section aria-labelledby="delivered-heading" className="space-y-3 lg:col-span-2">
                    <h2 id="delivered-heading" className="font-serif text-lg font-semibold">
                        Delivered notifications
                    </h2>
                    {notifications.length === 0 ? (
                        <p className="text-sm text-muted-foreground">This run sent no notifications.</p>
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
                                            </div>
                                        </Td>
                                        <Td className="text-xs break-all">{notification.recipient}</Td>
                                        <Td>
                                            <StatusBadge status={notification.status} />
                                            {notification.error ? (
                                                <div className="text-xs text-destructive">{notification.error}</div>
                                            ) : null}
                                        </Td>
                                        <Td className="text-muted-foreground">
                                            {formatDateTime(notification.sent_at)}
                                        </Td>
                                    </tr>
                                ))}
                            </tbody>
                        </Table>
                    )}
                    {webhook_deliveries.length > 0 ? (
                        <>
                            <h3 className="pt-2 font-semibold">Webhook deliveries for this event</h3>
                            <ul className="space-y-1 text-sm">
                                {webhook_deliveries.map((delivery) => (
                                    <li key={delivery.id}>
                                        <Link
                                            href={`/dashboard/developer/webhooks/${delivery.webhook_endpoint_id}`}
                                            className="text-primary hover:underline"
                                        >
                                            Delivery #{delivery.id}
                                        </Link>{' '}
                                        <StatusBadge status={delivery.status} />{' '}
                                        {delivery.status_code ? `HTTP ${delivery.status_code}` : ''} ·{' '}
                                        {delivery.attempts} attempt{delivery.attempts === 1 ? '' : 's'}
                                    </li>
                                ))}
                            </ul>
                        </>
                    ) : null}
                </section>
            </div>
        </AppLayout>
    );
}
