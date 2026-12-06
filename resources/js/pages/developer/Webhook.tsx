import { Form, Link } from '@inertiajs/react';
import { ArrowLeft, Send, Webhook as WebhookIcon } from 'lucide-react';

import { SecretReveal, StatusBadge } from '@/components/developer/shared';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input } from '@/components/ui/form';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';
import { LogFilters, Pager, type PageMeta } from '@/components/automations/log-controls';

interface Attempt {
    attempt: number;
    status_code: number | null;
    error: string | null;
    duration_ms: number | null;
    signed_at: number | null;
    created_at: string;
}

interface Delivery {
    id: number;
    event_type: string;
    status: string;
    status_code: number | null;
    response_summary: string | null;
    attempts: number;
    duration_ms: number | null;
    next_retry_at: string | null;
    delivered_at: string | null;
    created_at: string;
    payload: unknown;
    history: Attempt[];
}

interface Props {
    endpoint: {
        id: number;
        organization_id: number;
        url: string;
        description: string | null;
        event_types: string[];
        active: boolean;
        secret_hint: string | null;
        last_delivery_at: string | null;
    };
    deliveries: Delivery[];
    event_types: string[];
    max_attempts: number;
    pagination: PageMeta;
    filters: { status: string | null; from: string | null; to: string | null };
    statuses: string[];
}

export default function WebhookShow({
    endpoint,
    deliveries,
    event_types,
    max_attempts,
    pagination,
    filters,
    statuses,
}: Props) {
    const path = `/dashboard/developer/webhooks/${endpoint.id}`;
    return (
        <AppLayout title="Webhook endpoint">
            <Link
                href={`/dashboard/developer?organization=${endpoint.organization_id}`}
                className="mb-4 inline-flex items-center gap-1 text-sm text-primary hover:underline"
            >
                <ArrowLeft className="h-4 w-4" aria-hidden="true" /> Developer platform
            </Link>
            <PageHeader
                title={<span className="break-all">{endpoint.url}</span>}
                description={`Signing secret ${endpoint.secret_hint ?? ''} · last delivery ${formatDateTime(endpoint.last_delivery_at)}`}
                actions={
                    <Form action={`/dashboard/developer/webhooks/${endpoint.id}/test`} method="post">
                        {({ processing }) => (
                            <Button type="submit" variant="gold" disabled={processing}>
                                <Send className="h-4 w-4" aria-hidden="true" />{' '}
                                {processing ? 'Sending…' : 'Send test event'}
                            </Button>
                        )}
                    </Form>
                }
            />

            <SecretReveal />

            <div className="grid gap-6 xl:grid-cols-[1fr_360px]">
                <section aria-labelledby="deliveries-heading" className="space-y-3">
                    <h2 id="deliveries-heading" className="font-serif text-lg font-semibold">
                        Delivery log
                    </h2>
                    <LogFilters
                        path={path}
                        base={{}}
                        filters={filters}
                        selects={[
                            {
                                name: 'status',
                                label: 'Status',
                                options: statuses.map((value) => ({ value, label: value })),
                            },
                        ]}
                    />
                    <p className="text-sm text-muted-foreground">
                        Failures on timeouts, 408, 429, and 5xx responses retry with exponential backoff for up to{' '}
                        {max_attempts} attempts. Replay re-sends the same event id with a fresh signature.
                    </p>
                    {deliveries.length === 0 ? (
                        <EmptyState
                            icon={<WebhookIcon className="h-8 w-8" />}
                            title="No deliveries yet"
                            description="Send a test event to check your endpoint."
                        />
                    ) : (
                        <Table>
                            <thead>
                                <tr>
                                    <Th>Event</Th>
                                    <Th>Status</Th>
                                    <Th>Attempts</Th>
                                    <Th>Created</Th>
                                    <Th>
                                        <span className="sr-only">Actions</span>
                                    </Th>
                                </tr>
                            </thead>
                            <tbody>
                                {deliveries.map((delivery) => (
                                    <tr key={delivery.id}>
                                        <Td>
                                            <code className="font-mono text-xs">{delivery.event_type}</code>
                                            <div className="text-xs text-muted-foreground">#{delivery.id}</div>
                                            <details className="mt-1 text-xs">
                                                <summary className="cursor-pointer text-primary">
                                                    Payload &amp; attempts
                                                </summary>
                                                <pre className="mt-2 max-h-56 overflow-auto rounded bg-muted p-2">
                                                    {JSON.stringify(delivery.payload, null, 2)}
                                                </pre>
                                                <ol className="mt-2 space-y-1">
                                                    {delivery.history.map((attempt) => (
                                                        <li key={attempt.attempt}>
                                                            Attempt {attempt.attempt}:{' '}
                                                            {attempt.status_code
                                                                ? `HTTP ${attempt.status_code}`
                                                                : 'no response'}
                                                            {attempt.duration_ms !== null
                                                                ? ` · ${attempt.duration_ms} ms`
                                                                : ''}
                                                            {attempt.signed_at
                                                                ? ` · signed t=${attempt.signed_at}`
                                                                : ''}
                                                            {attempt.error ? ` · ${attempt.error}` : ''}
                                                        </li>
                                                    ))}
                                                </ol>
                                            </details>
                                        </Td>
                                        <Td>
                                            <StatusBadge status={delivery.status} />
                                            <div className="mt-1 text-xs text-muted-foreground">
                                                {delivery.status_code ? `HTTP ${delivery.status_code}` : null}
                                                {delivery.next_retry_at
                                                    ? ` · retry ${formatDateTime(delivery.next_retry_at)}`
                                                    : null}
                                            </div>
                                            {delivery.response_summary ? (
                                                <div className="text-xs text-destructive">
                                                    {delivery.response_summary}
                                                </div>
                                            ) : null}
                                        </Td>
                                        <Td className="tabular-nums">{delivery.attempts}</Td>
                                        <Td className="text-muted-foreground">{formatDateTime(delivery.created_at)}</Td>
                                        <Td className="text-right">
                                            {delivery.status === 'sending' ? null : (
                                                <Form
                                                    action={`/dashboard/developer/deliveries/${delivery.id}/replay`}
                                                    method="post"
                                                >
                                                    {({ processing }) => (
                                                        <Button
                                                            type="submit"
                                                            variant="outline"
                                                            size="sm"
                                                            disabled={processing}
                                                        >
                                                            Replay
                                                        </Button>
                                                    )}
                                                </Form>
                                            )}
                                        </Td>
                                    </tr>
                                ))}
                            </tbody>
                        </Table>
                    )}
                    <Pager path={path} query={filters} meta={pagination} label="Delivery log pages" />
                </section>

                <aside className="space-y-6">
                    <Card>
                        <CardHeader>
                            <CardTitle>Endpoint settings</CardTitle>
                            <CardDescription>Disabled endpoints receive no events except tests.</CardDescription>
                        </CardHeader>
                        <CardContent>
                            <Form
                                action={`/dashboard/developer/webhooks/${endpoint.id}`}
                                method="put"
                                className="grid gap-4"
                            >
                                {({ errors, processing }) => (
                                    <>
                                        <Field label="Endpoint URL" htmlFor="url" error={errors.url}>
                                            <Input
                                                id="url"
                                                name="url"
                                                type="url"
                                                defaultValue={endpoint.url}
                                                required
                                            />
                                        </Field>
                                        <Field label="Description" htmlFor="description" error={errors.description}>
                                            <Input
                                                id="description"
                                                name="description"
                                                defaultValue={endpoint.description ?? ''}
                                            />
                                        </Field>
                                        <Checkbox
                                            name="active"
                                            value="1"
                                            defaultChecked={endpoint.active}
                                            label="Active"
                                        />
                                        <fieldset className="grid gap-2">
                                            <legend className="mb-1 text-sm font-medium">
                                                Events (none selected = all)
                                            </legend>
                                            {event_types.map((event) => (
                                                <Checkbox
                                                    key={event}
                                                    name="event_types[]"
                                                    value={event}
                                                    defaultChecked={endpoint.event_types.includes(event)}
                                                    label={<code className="font-mono text-xs">{event}</code>}
                                                />
                                            ))}
                                        </fieldset>
                                        <Button type="submit" disabled={processing}>
                                            Save
                                        </Button>
                                    </>
                                )}
                            </Form>
                            <Form
                                action={`/dashboard/developer/webhooks/${endpoint.id}`}
                                method="delete"
                                className="mt-4 border-t pt-4"
                                onBefore={() => confirm('Delete this endpoint and its delivery log?')}
                            >
                                {({ processing }) => (
                                    <Button type="submit" variant="destructive" size="sm" disabled={processing}>
                                        Delete endpoint
                                    </Button>
                                )}
                            </Form>
                        </CardContent>
                    </Card>
                </aside>
            </div>
        </AppLayout>
    );
}
