import { Form, Link, router } from '@inertiajs/react';
import { Trash2 } from 'lucide-react';

import { PlanStatusBadge } from '@/components/badges/badge-medal';
import { CompetencyPicker, toIso } from '@/components/badges/competency-picker';
import type { Choice, PlanStatus } from '@/components/badges/types';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, Select, Textarea } from '@/components/ui/form';
import { EmptyState, PageHeader, Progress, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDate, percent } from '@/lib/utils';

interface Props {
    organization: { id: number; name: string };
    template: { id: number; name: string; description: string | null; due_at: string | null };
    selected: number[];
    competencies: Choice[];
    plans: {
        id: number;
        user_id: number;
        learner: string;
        email: string;
        status: PlanStatus;
        due_at: string | null;
        proficient: number;
    }[];
    members: Choice[];
    cohorts: Choice[];
    linked_cohorts: number[];
}

const toLocal = (value: string | null) => {
    if (!value) return '';
    const date = new Date(value);
    return new Date(date.getTime() - date.getTimezoneOffset() * 60000).toISOString().slice(0, 16);
};

export default function Template({
    organization,
    template,
    selected,
    competencies,
    plans,
    members,
    cohorts,
    linked_cohorts,
}: Props) {
    const base = `/dashboard/learning-plans/templates/${template.id}`;
    const planned = new Set(plans.map((plan) => plan.user_id));
    const unplanned = members.filter((member) => !planned.has(member.id));

    return (
        <AppLayout title={`${template.name} · Learning plan template`}>
            <PageHeader
                eyebrow={organization.name}
                title={template.name}
                description={template.description ?? undefined}
                actions={
                    <>
                        <LinkButton href="/dashboard/learning-plans/templates" variant="ghost">
                            All templates
                        </LinkButton>
                        <Button
                            variant="outline"
                            onClick={() => {
                                if (
                                    confirm(`Delete ${template.name}? Plans already assigned stay with their learners.`)
                                )
                                    router.delete(base);
                            }}
                        >
                            <Trash2 className="h-4 w-4" aria-hidden="true" /> Delete
                        </Button>
                    </>
                }
            />

            <div className="mb-6 grid gap-6 lg:grid-cols-2">
                <Card>
                    <CardHeader>
                        <CardTitle>Assign to people</CardTitle>
                        <CardDescription>Each person gets their own active plan; nobody gets it twice.</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <Form
                            action={`${base}/assignments`}
                            method="post"
                            options={{ preserveScroll: true }}
                            resetOnSuccess
                            className="grid gap-3"
                        >
                            {({ errors, processing }) => (
                                <>
                                    <Field
                                        label="Members"
                                        htmlFor="assign-users"
                                        error={errors.user_ids}
                                        hint="Hold Ctrl or ⌘ to choose several."
                                    >
                                        <Select id="assign-users" name="user_ids[]" multiple size={6}>
                                            {unplanned.map((member) => (
                                                <option key={member.id} value={member.id}>
                                                    {member.label}
                                                </option>
                                            ))}
                                        </Select>
                                    </Field>
                                    <div>
                                        <Button type="submit" disabled={processing}>
                                            Assign plan
                                        </Button>
                                    </div>
                                </>
                            )}
                        </Form>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>Assign to a cohort</CardTitle>
                        <CardDescription>
                            Current members get a plan now, and people who join later get one automatically.
                        </CardDescription>
                    </CardHeader>
                    <CardContent className="grid gap-3">
                        {linked_cohorts.length > 0 ? (
                            <p className="text-sm">
                                Linked:{' '}
                                {cohorts
                                    .filter((cohort) => linked_cohorts.includes(cohort.id))
                                    .map((cohort) => cohort.label)
                                    .join(', ')}
                            </p>
                        ) : null}
                        <Form
                            action={`${base}/assignments`}
                            method="post"
                            options={{ preserveScroll: true }}
                            className="flex flex-wrap items-end gap-3"
                        >
                            {({ errors, processing }) => (
                                <>
                                    <Field
                                        label="Cohort"
                                        htmlFor="assign-cohort"
                                        error={errors.cohort_id}
                                        className="min-w-56 flex-1"
                                    >
                                        <Select id="assign-cohort" name="cohort_id" required defaultValue="">
                                            <option value="" disabled>
                                                {cohorts.length ? 'Choose a cohort…' : 'No cohorts yet'}
                                            </option>
                                            {cohorts.map((cohort) => (
                                                <option key={cohort.id} value={cohort.id}>
                                                    {cohort.label}
                                                </option>
                                            ))}
                                        </Select>
                                    </Field>
                                    <Button type="submit" variant="outline" disabled={processing}>
                                        Link cohort
                                    </Button>
                                </>
                            )}
                        </Form>
                    </CardContent>
                </Card>
            </div>

            <Card className="mb-6">
                <CardHeader>
                    <CardTitle>Plans from this template</CardTitle>
                </CardHeader>
                <CardContent>
                    {plans.length === 0 ? (
                        <EmptyState title="Not assigned to anyone yet" />
                    ) : (
                        <Table>
                            <thead>
                                <tr>
                                    <Th>Learner</Th>
                                    <Th>Status</Th>
                                    <Th>Progress</Th>
                                    <Th>Due</Th>
                                </tr>
                            </thead>
                            <tbody>
                                {plans.map((plan) => (
                                    <tr key={plan.id}>
                                        <Td>
                                            <Link
                                                href={`/dashboard/learning-plans/${plan.id}`}
                                                className="font-medium hover:underline"
                                            >
                                                {plan.learner}
                                            </Link>
                                            <div className="text-xs text-muted-foreground">{plan.email}</div>
                                        </Td>
                                        <Td>
                                            <PlanStatusBadge status={plan.status} />
                                        </Td>
                                        <Td>
                                            <div className="flex items-center gap-2">
                                                <Progress
                                                    value={percent(plan.proficient, selected.length)}
                                                    label={`${plan.learner} plan progress`}
                                                    className="w-24"
                                                />
                                                <span className="text-xs tabular-nums">
                                                    {plan.proficient}/{selected.length}
                                                </span>
                                            </div>
                                        </Td>
                                        <Td>{formatDate(plan.due_at)}</Td>
                                    </tr>
                                ))}
                            </tbody>
                        </Table>
                    )}
                </CardContent>
            </Card>

            <Card>
                <CardHeader>
                    <CardTitle>Edit template</CardTitle>
                    <CardDescription>Changes apply to plans you assign from now on.</CardDescription>
                </CardHeader>
                <CardContent>
                    <Form
                        action={base}
                        method="put"
                        options={{ preserveScroll: true }}
                        transform={(data) => ({ ...data, due_at: toIso(data.due_at as FormDataEntryValue | null) })}
                        className="grid gap-3"
                    >
                        {({ errors, processing }) => (
                            <>
                                <div className="grid gap-3 md:grid-cols-2">
                                    <Field label="Name" htmlFor="edit-name" error={errors.name}>
                                        <Input id="edit-name" name="name" defaultValue={template.name} required />
                                    </Field>
                                    <Field label="Due" htmlFor="edit-due" error={errors.due_at}>
                                        <Input
                                            id="edit-due"
                                            name="due_at"
                                            type="datetime-local"
                                            defaultValue={toLocal(template.due_at)}
                                        />
                                    </Field>
                                </div>
                                <Field label="Description" htmlFor="edit-description" error={errors.description}>
                                    <Textarea
                                        id="edit-description"
                                        name="description"
                                        defaultValue={template.description ?? ''}
                                        rows={2}
                                    />
                                </Field>
                                <CompetencyPicker choices={competencies} selected={selected} />
                                {errors.competency_ids ? (
                                    <p className="text-sm text-destructive" role="alert">
                                        {errors.competency_ids}
                                    </p>
                                ) : null}
                                <div>
                                    <Button type="submit" disabled={processing}>
                                        Save template
                                    </Button>
                                </div>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>
        </AppLayout>
    );
}
