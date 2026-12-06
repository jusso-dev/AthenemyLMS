import { Form, Link, usePage } from '@inertiajs/react';
import { FlaskConical, Sparkles, Workflow } from 'lucide-react';

import { eventLabel, RuleForm, type RuleOptions, type RuleRow } from '@/components/automations/rule-form';
import { OrganizationSwitcher, StatusBadge, type ManagedOrganization } from '@/components/developer/shared';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { LogFilters, Pager, type PageMeta } from '@/components/automations/log-controls';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface RunRow {
    id: number;
    rule_id: number | null;
    rule_name: string | null;
    action_type: string | null;
    event_type: string | null;
    status: string;
    attempts: number;
    error: string | null;
    next_retry_at: string | null;
    finished_at: string | null;
    created_at: string;
}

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

interface Preset {
    key: string;
    name: string;
    description: string;
    event_type: string;
    action_type: string;
}

interface RecipeTest {
    rule_id: number;
    enabled: boolean;
    event: { type: string; payload: Record<string, unknown>; course_id: number | null };
    preview: {
        channel?: string;
        recipient?: string;
        subject?: string;
        title?: string;
        text?: string | null;
        url?: string;
        would?: string;
        error?: string;
        payload?: unknown;
    };
}

interface Props {
    organization: ManagedOrganization;
    organizations: ManagedOrganization[];
    rules: RuleRow[];
    runs: RunRow[];
    runs_pagination: PageMeta;
    notifications: NotificationRow[];
    filters: { status: string | null; rule: number | null; from: string | null; to: string | null };
    options: RuleOptions;
    presets: Preset[];
}

const statuses = ['pending', 'running', 'retrying', 'succeeded', 'skipped', 'failed'];

function RecipeTestResult({ result }: { result: RecipeTest }) {
    const preview = result.preview;
    return (
        <div
            role="status"
            aria-label="Recipe test result"
            className="mt-3 space-y-2 rounded-md border border-dashed bg-muted/40 p-3 text-sm"
        >
            <div className="font-medium">
                Dry run for <code>{result.event.type}</code> — nothing was sent or saved.
            </div>
            {preview.error ? <p className="text-destructive">{preview.error}</p> : null}
            {preview.subject ? (
                <p>
                    Email to <strong>{preview.recipient}</strong>: “{preview.subject}”
                </p>
            ) : null}
            {preview.title ? (
                <p>
                    In-app to <strong>{preview.recipient}</strong>: “{preview.title}”
                </p>
            ) : null}
            {preview.would ? <p>Would {preview.would}.</p> : null}
            {preview.text ? (
                <pre className="max-h-48 overflow-auto rounded bg-card p-2 text-xs whitespace-pre-wrap">
                    {preview.text}
                </pre>
            ) : null}
            <details>
                <summary className="cursor-pointer text-xs text-primary">Sample event payload</summary>
                <pre className="mt-1 max-h-48 overflow-auto rounded bg-card p-2 text-xs">
                    {JSON.stringify(result.event.payload, null, 2)}
                </pre>
            </details>
        </div>
    );
}

export default function AutomationsIndex({
    organization,
    organizations,
    rules,
    runs,
    runs_pagination,
    notifications,
    filters,
    options,
    presets,
}: Props) {
    const actionLabel = (value: string | null) =>
        options.actions.find((item) => item.value === value)?.label ?? value ?? '—';
    const flash = usePage().flash as { recipe_test?: RecipeTest } | undefined;
    const recipeTest = flash?.recipe_test && typeof flash.recipe_test === 'object' ? flash.recipe_test : null;
    const installed = new Set(rules.map((rule) => (rule.config as { preset?: string }).preset).filter(Boolean));

    return (
        <AppLayout title="Automations">
            <PageHeader
                eyebrow={organization.name}
                title="Automations"
                description="Lifecycle emails, in-app nudges, enrolments, cohorts, and webhooks that run themselves. Every run is logged and can be replayed."
                actions={
                    <OrganizationSwitcher
                        organization={organization}
                        organizations={organizations}
                        path="/dashboard/automations"
                    />
                }
            />

            <div className="grid gap-6 xl:grid-cols-[1fr_380px]">
                <div className="min-w-0 space-y-8">
                    <section aria-labelledby="presets-heading" className="space-y-3">
                        <h2 id="presets-heading" className="flex items-center gap-2 font-serif text-lg font-semibold">
                            <Sparkles className="h-4 w-4 text-gold" aria-hidden="true" /> Built-in recipes
                        </h2>
                        <ul className="grid gap-3 sm:grid-cols-2">
                            {presets.map((preset) => (
                                <li key={preset.key} className="rounded-lg border bg-card p-4">
                                    <div className="font-medium">{preset.name}</div>
                                    <p className="mt-1 text-sm text-muted-foreground">{preset.description}</p>
                                    <Form
                                        action={`/dashboard/automations/organizations/${organization.id}/presets`}
                                        method="post"
                                        className="mt-3"
                                    >
                                        {({ processing }) => (
                                            <>
                                                <input type="hidden" name="preset" value={preset.key} />
                                                <Button
                                                    type="submit"
                                                    size="sm"
                                                    variant={installed.has(preset.key) ? 'outline' : 'default'}
                                                    disabled={processing}
                                                    aria-label={`${installed.has(preset.key) ? 'Add another' : 'Add recipe'}: ${preset.name}`}
                                                >
                                                    {installed.has(preset.key) ? 'Add another' : 'Add recipe'}
                                                </Button>
                                            </>
                                        )}
                                    </Form>
                                </li>
                            ))}
                        </ul>
                    </section>

                    <section aria-labelledby="rules-heading" className="space-y-3">
                        <h2 id="rules-heading" className="font-serif text-lg font-semibold">
                            Recipes
                        </h2>
                        {rules.length === 0 ? (
                            <EmptyState
                                icon={<Workflow className="h-8 w-8" />}
                                title="No automations yet"
                                description="Build a recipe on the right: for example, send a welcome email when a learner enrols."
                            />
                        ) : (
                            <ul className="space-y-3">
                                {rules.map((rule) => (
                                    <li key={rule.id} id={`rule-${rule.id}`}>
                                        <Card>
                                            <CardContent className="space-y-3 pt-5">
                                                <div className="flex flex-wrap items-start justify-between gap-3">
                                                    <div>
                                                        <div className="font-semibold">{rule.name}</div>
                                                        <div className="text-sm text-muted-foreground">
                                                            When <strong>{eventLabel(rule.event_type)}</strong> →{' '}
                                                            {actionLabel(rule.action_type)}
                                                        </div>
                                                        <div className="mt-1 flex flex-wrap gap-2 text-xs">
                                                            <Badge variant={rule.enabled ? 'success' : 'secondary'}>
                                                                {rule.enabled ? 'Enabled' : 'Paused'}
                                                            </Badge>
                                                            <Badge variant="outline">{rule.runs} runs</Badge>
                                                            {rule.failed_runs > 0 ? (
                                                                <Badge variant="destructive">
                                                                    {rule.failed_runs} failed
                                                                </Badge>
                                                            ) : null}
                                                        </div>
                                                    </div>
                                                    <div className="flex gap-2">
                                                        <Form
                                                            action={`/dashboard/automations/rules/${rule.id}/test`}
                                                            method="post"
                                                        >
                                                            {({ processing }) => (
                                                                <Button
                                                                    type="submit"
                                                                    variant="outline"
                                                                    size="sm"
                                                                    disabled={processing}
                                                                    aria-label={`Test recipe ${rule.name}`}
                                                                >
                                                                    <FlaskConical
                                                                        className="h-3.5 w-3.5"
                                                                        aria-hidden="true"
                                                                    />
                                                                    Test
                                                                </Button>
                                                            )}
                                                        </Form>
                                                        <Form
                                                            action={`/dashboard/automations/rules/${rule.id}/toggle`}
                                                            method="post"
                                                        >
                                                            {({ processing }) => (
                                                                <Button
                                                                    type="submit"
                                                                    variant="outline"
                                                                    size="sm"
                                                                    disabled={processing}
                                                                >
                                                                    {rule.enabled ? 'Pause' : 'Enable'}
                                                                </Button>
                                                            )}
                                                        </Form>
                                                        <Form
                                                            action={`/dashboard/automations/rules/${rule.id}`}
                                                            method="delete"
                                                            onBefore={() =>
                                                                confirm(
                                                                    `Delete “${rule.name}”? Its run history is kept.`,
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
                                                                    Delete
                                                                </Button>
                                                            )}
                                                        </Form>
                                                    </div>
                                                </div>
                                                {recipeTest?.rule_id === rule.id ? (
                                                    <RecipeTestResult result={recipeTest} />
                                                ) : null}
                                                <details>
                                                    <summary className="cursor-pointer text-sm text-primary">
                                                        Edit recipe
                                                    </summary>
                                                    <div className="mt-4">
                                                        <RuleForm
                                                            action={`/dashboard/automations/rules/${rule.id}`}
                                                            method="put"
                                                            rule={rule}
                                                            options={options}
                                                            submitLabel="Save recipe"
                                                        />
                                                    </div>
                                                </details>
                                            </CardContent>
                                        </Card>
                                    </li>
                                ))}
                            </ul>
                        )}
                    </section>

                    <section aria-labelledby="runs-heading" className="space-y-3">
                        <div className="flex flex-wrap items-end justify-between gap-3">
                            <h2 id="runs-heading" className="font-serif text-lg font-semibold">
                                Runs
                            </h2>
                            <Link
                                href={`/dashboard/automations/runs?organization=${organization.id}`}
                                className="text-sm text-primary underline-offset-4 hover:underline"
                            >
                                Full run history
                            </Link>
                        </div>
                        <LogFilters
                            path="/dashboard/automations"
                            base={{ organization: organization.id }}
                            filters={filters}
                            selects={[
                                {
                                    name: 'status',
                                    label: 'Status',
                                    options: statuses.map((status) => ({ value: status, label: status })),
                                },
                                {
                                    name: 'rule',
                                    label: 'Recipe',
                                    options: rules.map((rule) => ({ value: String(rule.id), label: rule.name })),
                                },
                            ]}
                        />
                        {runs.length === 0 ? (
                            <p className="text-sm text-muted-foreground">No runs match.</p>
                        ) : (
                            <Table>
                                <thead>
                                    <tr>
                                        <Th>Run</Th>
                                        <Th>Status</Th>
                                        <Th>Attempts</Th>
                                        <Th>Created</Th>
                                        <Th>
                                            <span className="sr-only">Replay</span>
                                        </Th>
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
                                                    {run.rule_name ?? 'Deleted recipe'}
                                                </Link>
                                                <div className="text-xs text-muted-foreground">
                                                    #{run.id} · {run.event_type ? eventLabel(run.event_type) : '—'} →{' '}
                                                    {actionLabel(run.action_type)}
                                                </div>
                                            </Td>
                                            <Td>
                                                <StatusBadge status={run.status} />
                                                {run.error ? (
                                                    <div className="mt-1 max-w-xs text-xs text-destructive">
                                                        {run.error}
                                                    </div>
                                                ) : null}
                                                {run.next_retry_at ? (
                                                    <div className="text-xs text-muted-foreground">
                                                        retry {formatDateTime(run.next_retry_at)}
                                                    </div>
                                                ) : null}
                                            </Td>
                                            <Td className="tabular-nums">{run.attempts}</Td>
                                            <Td className="text-muted-foreground">{formatDateTime(run.created_at)}</Td>
                                            <Td className="text-right">
                                                {run.status === 'running' ? null : (
                                                    <Form
                                                        action={`/dashboard/automations/runs/${run.id}/replay`}
                                                        method="post"
                                                        className="flex flex-col items-end gap-1"
                                                    >
                                                        {({ processing }) => (
                                                            <>
                                                                <Button
                                                                    type="submit"
                                                                    variant="outline"
                                                                    size="sm"
                                                                    disabled={processing}
                                                                >
                                                                    Replay
                                                                </Button>
                                                                {run.status === 'succeeded' ? (
                                                                    <label className="inline-flex items-center gap-1 text-xs text-muted-foreground">
                                                                        <input
                                                                            type="checkbox"
                                                                            name="force"
                                                                            value="1"
                                                                            className="h-3 w-3"
                                                                        />{' '}
                                                                        Force (send again)
                                                                    </label>
                                                                ) : null}
                                                            </>
                                                        )}
                                                    </Form>
                                                )}
                                            </Td>
                                        </tr>
                                    ))}
                                </tbody>
                            </Table>
                        )}
                        <Pager
                            path="/dashboard/automations"
                            query={{ organization: organization.id, ...filters }}
                            meta={runs_pagination}
                            label="Runs pages"
                        />
                    </section>

                    <section aria-labelledby="log-heading" className="space-y-3">
                        <div className="flex flex-wrap items-end justify-between gap-3">
                            <h2 id="log-heading" className="font-serif text-lg font-semibold">
                                Notification log
                            </h2>
                            <Link
                                href={`/dashboard/automations/notifications?organization=${organization.id}`}
                                className="text-sm text-primary underline-offset-4 hover:underline"
                            >
                                Full notification log
                            </Link>
                        </div>
                        {notifications.length === 0 ? (
                            <p className="text-sm text-muted-foreground">No notifications sent yet.</p>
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
                                                    {notification.automation_run_id
                                                        ? ` · run #${notification.automation_run_id}`
                                                        : ''}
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
                                            <Td className="text-muted-foreground">
                                                {formatDateTime(notification.sent_at)}
                                            </Td>
                                        </tr>
                                    ))}
                                </tbody>
                            </Table>
                        )}
                    </section>
                </div>

                <aside>
                    <Card className="xl:sticky xl:top-6">
                        <CardHeader>
                            <CardTitle>New recipe</CardTitle>
                            <CardDescription>
                                Choose a trigger, an optional course, and what should happen.
                            </CardDescription>
                        </CardHeader>
                        <CardContent>
                            <RuleForm
                                action={`/dashboard/automations/organizations/${organization.id}/rules`}
                                method="post"
                                options={options}
                                submitLabel="Create recipe"
                            />
                        </CardContent>
                    </Card>
                </aside>
            </div>
        </AppLayout>
    );
}
