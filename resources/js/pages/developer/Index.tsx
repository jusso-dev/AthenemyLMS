import { Form, Link } from '@inertiajs/react';
import { BookOpenText, ScrollText, KeyRound, Webhook } from 'lucide-react';

import { OrganizationSwitcher, SecretReveal, type ManagedOrganization } from '@/components/developer/shared';
import { Badge } from '@/components/ui/badge';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input } from '@/components/ui/form';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDate, formatDateTime } from '@/lib/utils';

interface ApiKeyRow {
    id: number;
    name: string;
    key_prefix: string;
    scopes: string[];
    rate_limit_per_minute: number;
    expires_at: string | null;
    revoked_at: string | null;
    last_used_at: string | null;
    created_at: string;
}

interface EndpointRow {
    id: number;
    url: string;
    description: string | null;
    event_types: string[];
    active: boolean;
    secret_hint: string | null;
    last_delivery_at: string | null;
    failed_deliveries: number;
}

interface Props {
    organization: ManagedOrganization;
    organizations: ManagedOrganization[];
    keys: ApiKeyRow[];
    endpoints: EndpointRow[];
    scopes: { value: string; description: string }[];
    event_types: string[];
    api_base: string;
}

function keyState(key: ApiKeyRow) {
    if (key.revoked_at) return <Badge variant="destructive">Revoked</Badge>;
    if (key.expires_at && new Date(key.expires_at) < new Date()) return <Badge variant="warning">Expired</Badge>;
    return <Badge variant="success">Active</Badge>;
}

export default function DeveloperIndex({
    organization,
    organizations,
    keys,
    endpoints,
    scopes,
    event_types,
    api_base,
}: Props) {
    return (
        <AppLayout title="Developer">
            <PageHeader
                eyebrow={organization.name}
                title="Developer platform"
                description={
                    <>
                        Integrate with Athenemy using scoped API keys and signed webhooks. Base URL{' '}
                        <code className="font-mono">{api_base}</code>
                    </>
                }
                actions={
                    <>
                        <OrganizationSwitcher
                            organization={organization}
                            organizations={organizations}
                            path="/dashboard/developer"
                        />
                        <LinkButton
                            href={`/dashboard/developer/api-logs?organization=${organization.id}`}
                            variant="outline"
                        >
                            <ScrollText className="h-4 w-4" aria-hidden="true" /> API logs
                        </LinkButton>
                        <LinkButton href="/dashboard/developer/docs" variant="outline">
                            <BookOpenText className="h-4 w-4" aria-hidden="true" /> API reference
                        </LinkButton>
                    </>
                }
            />

            <SecretReveal />

            <div className="grid gap-6 xl:grid-cols-[1fr_380px]">
                <section aria-labelledby="keys-heading" className="space-y-4">
                    <h2 id="keys-heading" className="font-serif text-lg font-semibold">
                        API keys
                    </h2>
                    {keys.length === 0 ? (
                        <EmptyState
                            icon={<KeyRound className="h-8 w-8" />}
                            title="No API keys yet"
                            description="Create a key to call the API from your CRM, HRIS, or data warehouse."
                        />
                    ) : (
                        <Table>
                            <thead>
                                <tr>
                                    <Th>Name</Th>
                                    <Th>Key</Th>
                                    <Th>Scopes</Th>
                                    <Th>Last used</Th>
                                    <Th>Status</Th>
                                    <Th>
                                        <span className="sr-only">Actions</span>
                                    </Th>
                                </tr>
                            </thead>
                            <tbody>
                                {keys.map((key) => (
                                    <tr key={key.id}>
                                        <Td className="font-medium">
                                            {key.name}
                                            <div className="text-xs text-muted-foreground">
                                                {key.rate_limit_per_minute}/min · expires{' '}
                                                {key.expires_at ? formatDate(key.expires_at) : 'never'}
                                            </div>
                                        </Td>
                                        <Td>
                                            <code className="font-mono text-xs">{key.key_prefix}…</code>
                                        </Td>
                                        <Td>
                                            <div className="flex max-w-xs flex-wrap gap-1">
                                                {key.scopes.map((scope) => (
                                                    <Badge key={scope} variant="outline">
                                                        {scope}
                                                    </Badge>
                                                ))}
                                            </div>
                                        </Td>
                                        <Td className="text-muted-foreground">{formatDateTime(key.last_used_at)}</Td>
                                        <Td>{keyState(key)}</Td>
                                        <Td className="text-right">
                                            {key.revoked_at ? null : (
                                                <Form
                                                    action={`/dashboard/developer/api-keys/${key.id}`}
                                                    method="delete"
                                                    onBefore={() =>
                                                        confirm(
                                                            `Revoke “${key.name}”? Integrations using it will stop working immediately.`,
                                                        )
                                                    }
                                                >
                                                    {({ processing }) => (
                                                        <Button
                                                            type="submit"
                                                            variant="ghost"
                                                            size="sm"
                                                            disabled={processing}
                                                        >
                                                            Revoke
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

                    <h2 id="webhooks-heading" className="pt-4 font-serif text-lg font-semibold">
                        Webhook endpoints
                    </h2>
                    {endpoints.length === 0 ? (
                        <EmptyState
                            icon={<Webhook className="h-8 w-8" />}
                            title="No webhook endpoints"
                            description="Receive signed events when learners enrol, complete courses, or earn certificates."
                        />
                    ) : (
                        <Table aria-labelledby="webhooks-heading">
                            <thead>
                                <tr>
                                    <Th>URL</Th>
                                    <Th>Events</Th>
                                    <Th>Last delivery</Th>
                                    <Th>Status</Th>
                                </tr>
                            </thead>
                            <tbody>
                                {endpoints.map((endpoint) => (
                                    <tr key={endpoint.id}>
                                        <Td>
                                            <Link
                                                href={`/dashboard/developer/webhooks/${endpoint.id}`}
                                                className="font-medium break-all text-primary hover:underline"
                                            >
                                                {endpoint.url}
                                            </Link>
                                            {endpoint.description ? (
                                                <div className="text-xs text-muted-foreground">
                                                    {endpoint.description}
                                                </div>
                                            ) : null}
                                        </Td>
                                        <Td className="text-xs text-muted-foreground">
                                            {endpoint.event_types.length === 0
                                                ? 'All events'
                                                : endpoint.event_types.join(', ')}
                                        </Td>
                                        <Td className="text-muted-foreground">
                                            {formatDateTime(endpoint.last_delivery_at)}
                                        </Td>
                                        <Td>
                                            <div className="flex flex-col items-start gap-1">
                                                <Badge variant={endpoint.active ? 'success' : 'secondary'}>
                                                    {endpoint.active ? 'Active' : 'Disabled'}
                                                </Badge>
                                                {endpoint.failed_deliveries > 0 ? (
                                                    <Badge variant="destructive">
                                                        {endpoint.failed_deliveries} failed
                                                    </Badge>
                                                ) : null}
                                            </div>
                                        </Td>
                                    </tr>
                                ))}
                            </tbody>
                        </Table>
                    )}
                </section>

                <aside className="space-y-6">
                    <Card>
                        <CardHeader>
                            <CardTitle>Create an API key</CardTitle>
                            <CardDescription>The full key is shown once. We store only a SHA-256 hash.</CardDescription>
                        </CardHeader>
                        <CardContent>
                            <Form
                                action="/dashboard/developer/api-keys"
                                method="post"
                                className="grid gap-4"
                                resetOnSuccess
                            >
                                {({ errors, processing }) => (
                                    <>
                                        <input type="hidden" name="organization_id" value={organization.id} />
                                        <Field label="Name" htmlFor="key-name" error={errors.name}>
                                            <Input
                                                id="key-name"
                                                name="name"
                                                placeholder="HRIS sync"
                                                required
                                                maxLength={120}
                                            />
                                        </Field>
                                        <fieldset className="grid gap-2">
                                            <legend className="mb-1 text-sm font-medium">Scopes</legend>
                                            {scopes.map((scope) => (
                                                <Checkbox
                                                    key={scope.value}
                                                    name="scopes[]"
                                                    value={scope.value}
                                                    label={
                                                        <span>
                                                            <code className="font-mono text-xs">{scope.value}</code>
                                                            <span className="block text-xs text-muted-foreground">
                                                                {scope.description}
                                                            </span>
                                                        </span>
                                                    }
                                                />
                                            ))}
                                            {errors.scopes ? (
                                                <p className="text-sm text-destructive">{errors.scopes}</p>
                                            ) : null}
                                        </fieldset>
                                        <div className="grid grid-cols-2 gap-3">
                                            <Field
                                                label="Expires on"
                                                htmlFor="key-expires"
                                                error={errors.expires_on}
                                                hint="Optional"
                                            >
                                                <Input id="key-expires" name="expires_on" type="date" />
                                            </Field>
                                            <Field
                                                label="Requests / min"
                                                htmlFor="key-rate"
                                                error={errors.rate_limit_per_minute}
                                            >
                                                <Input
                                                    id="key-rate"
                                                    name="rate_limit_per_minute"
                                                    type="number"
                                                    min={1}
                                                    max={10000}
                                                    defaultValue={120}
                                                />
                                            </Field>
                                        </div>
                                        <Button type="submit" disabled={processing}>
                                            Create key
                                        </Button>
                                    </>
                                )}
                            </Form>
                        </CardContent>
                    </Card>

                    <Card>
                        <CardHeader>
                            <CardTitle>Add a webhook endpoint</CardTitle>
                            <CardDescription>Public HTTPS only. Payloads are signed with HMAC-SHA256.</CardDescription>
                        </CardHeader>
                        <CardContent>
                            <Form
                                action="/dashboard/developer/webhooks"
                                method="post"
                                className="grid gap-4"
                                resetOnSuccess
                            >
                                {({ errors, processing }) => (
                                    <>
                                        <input type="hidden" name="organization_id" value={organization.id} />
                                        <Field label="Endpoint URL" htmlFor="endpoint-url" error={errors.url}>
                                            <Input
                                                id="endpoint-url"
                                                name="url"
                                                type="url"
                                                placeholder="https://example.com/athenemy"
                                                required
                                            />
                                        </Field>
                                        <Field
                                            label="Description"
                                            htmlFor="endpoint-description"
                                            error={errors.description}
                                        >
                                            <Input id="endpoint-description" name="description" maxLength={255} />
                                        </Field>
                                        <fieldset className="grid gap-2">
                                            <legend className="mb-1 text-sm font-medium">
                                                Events (none selected = all)
                                            </legend>
                                            {event_types.map((event) => (
                                                <Checkbox
                                                    key={event}
                                                    name="event_types[]"
                                                    value={event}
                                                    label={<code className="font-mono text-xs">{event}</code>}
                                                />
                                            ))}
                                            {errors.event_types ? (
                                                <p className="text-sm text-destructive">{errors.event_types}</p>
                                            ) : null}
                                        </fieldset>
                                        <Button type="submit" disabled={processing}>
                                            Add endpoint
                                        </Button>
                                    </>
                                )}
                            </Form>
                        </CardContent>
                    </Card>
                </aside>
            </div>
        </AppLayout>
    );
}
