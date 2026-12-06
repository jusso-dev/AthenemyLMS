import { Form, router } from '@inertiajs/react';
import { Trash2, UsersRound } from 'lucide-react';

import { CourseManageTabs, fromLocalInput, toLocalInput, type CourseRef } from '@/components/social/course-tabs';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, Select } from '@/components/ui/form';
import { EmptyState, PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDate } from '@/lib/utils';

interface Cohort {
    id: number;
    name: string;
    status: 'draft' | 'active' | 'archived';
    capacity: number | null;
    starts_at: string | null;
    ends_at: string | null;
    members: number;
}

interface Props {
    course: CourseRef;
    cohorts: Cohort[];
    members: { cohort_id: number; user_id: number; name: string; email: string }[];
    learners: { id: number; name: string; email: string }[];
}

const transform = (data: Record<string, unknown>) => ({
    ...data,
    starts_at: fromLocalInput(data.starts_at as FormDataEntryValue | null),
    ends_at: fromLocalInput(data.ends_at as FormDataEntryValue | null),
});

function CohortFields({ cohort, errors, prefix }: { cohort?: Cohort; errors: Record<string, string>; prefix: string }) {
    return (
        <>
            <Field label="Name" htmlFor={`${prefix}-name`} error={errors.name}>
                <Input id={`${prefix}-name`} name="name" defaultValue={cohort?.name} maxLength={120} required />
            </Field>
            <Field
                label="Capacity"
                htmlFor={`${prefix}-capacity`}
                error={errors.capacity}
                hint="Leave blank for unlimited."
            >
                <Input
                    id={`${prefix}-capacity`}
                    name="capacity"
                    type="number"
                    min={1}
                    defaultValue={cohort?.capacity ?? ''}
                />
            </Field>
            <Field label="Starts" htmlFor={`${prefix}-starts`} error={errors.starts_at}>
                <Input
                    id={`${prefix}-starts`}
                    name="starts_at"
                    type="datetime-local"
                    defaultValue={toLocalInput(cohort?.starts_at)}
                />
            </Field>
            <Field label="Ends" htmlFor={`${prefix}-ends`} error={errors.ends_at}>
                <Input
                    id={`${prefix}-ends`}
                    name="ends_at"
                    type="datetime-local"
                    defaultValue={toLocalInput(cohort?.ends_at)}
                />
            </Field>
            <Field label="Status" htmlFor={`${prefix}-status`} error={errors.status}>
                <Select id={`${prefix}-status`} name="status" defaultValue={cohort?.status ?? 'active'}>
                    <option value="draft">Draft</option>
                    <option value="active">Active</option>
                    <option value="archived">Archived</option>
                </Select>
            </Field>
        </>
    );
}

export default function Cohorts({ course, cohorts, members, learners }: Props) {
    const base = `/dashboard/courses/${course.slug}/cohorts`;

    return (
        <AppLayout title={`${course.title} · Cohorts`}>
            <PageHeader
                eyebrow={course.title}
                title="Cohorts"
                description="Group enrolled learners into scheduled cohorts with optional capacity."
            />
            <CourseManageTabs course={course} />

            <Card className="mb-6">
                <CardHeader>
                    <CardTitle>New cohort</CardTitle>
                </CardHeader>
                <CardContent>
                    <Form
                        action={base}
                        method="post"
                        transform={transform}
                        className="grid gap-3 md:grid-cols-5"
                        resetOnSuccess
                    >
                        {({ errors, processing }) => (
                            <>
                                <CohortFields errors={errors} prefix="new" />
                                <div className="md:col-span-5">
                                    <Button type="submit" disabled={processing}>
                                        Create cohort
                                    </Button>
                                </div>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>

            {cohorts.length === 0 ? (
                <EmptyState icon={<UsersRound className="h-8 w-8" />} title="No cohorts yet" />
            ) : (
                <div className="grid gap-4">
                    {cohorts.map((cohort) => {
                        const roster = members.filter((member) => member.cohort_id === cohort.id);
                        const available = learners.filter(
                            (learner) => !roster.some((member) => member.user_id === learner.id),
                        );
                        const full = cohort.capacity !== null && cohort.members >= cohort.capacity;
                        return (
                            <Card key={cohort.id}>
                                <CardHeader className="flex-row flex-wrap items-start justify-between gap-2">
                                    <div>
                                        <CardTitle>{cohort.name}</CardTitle>
                                        <CardDescription>
                                            {formatDate(cohort.starts_at)} – {formatDate(cohort.ends_at)} ·{' '}
                                            {cohort.members}
                                            {cohort.capacity ? ` / ${cohort.capacity}` : ''} members
                                        </CardDescription>
                                    </div>
                                    <div className="flex items-center gap-2">
                                        <Badge
                                            variant={cohort.status === 'active' ? 'success' : 'secondary'}
                                            className="capitalize"
                                        >
                                            {cohort.status}
                                        </Badge>
                                        {full ? <Badge variant="warning">Full</Badge> : null}
                                        <Button
                                            variant="ghost"
                                            size="icon"
                                            aria-label={`Delete ${cohort.name}`}
                                            onClick={() => {
                                                if (confirm(`Delete cohort "${cohort.name}"?`))
                                                    router.delete(`${base}/${cohort.id}`, { preserveScroll: true });
                                            }}
                                        >
                                            <Trash2 className="h-4 w-4" />
                                        </Button>
                                    </div>
                                </CardHeader>
                                <CardContent className="grid gap-4 lg:grid-cols-2">
                                    <section aria-label={`${cohort.name} members`}>
                                        <h3 className="mb-2 text-sm font-semibold">Members</h3>
                                        {roster.length === 0 ? (
                                            <p className="text-sm text-muted-foreground">No members yet.</p>
                                        ) : (
                                            <ul className="divide-y rounded-md border">
                                                {roster.map((member) => (
                                                    <li
                                                        key={member.user_id}
                                                        className="flex items-center justify-between gap-2 px-3 py-2 text-sm"
                                                    >
                                                        <span>
                                                            {member.name}{' '}
                                                            <span className="text-muted-foreground">
                                                                {member.email}
                                                            </span>
                                                        </span>
                                                        <Button
                                                            size="sm"
                                                            variant="ghost"
                                                            onClick={() =>
                                                                router.delete(
                                                                    `${base}/${cohort.id}/members/${member.user_id}`,
                                                                    { preserveScroll: true },
                                                                )
                                                            }
                                                        >
                                                            Remove<span className="sr-only"> {member.name}</span>
                                                        </Button>
                                                    </li>
                                                ))}
                                            </ul>
                                        )}
                                        <Form
                                            action={`${base}/${cohort.id}/members`}
                                            method="post"
                                            className="mt-3 flex flex-wrap items-end gap-2"
                                            options={{ preserveScroll: true }}
                                        >
                                            {({ errors, processing }) => (
                                                <Field
                                                    label="Add enrolled learner"
                                                    htmlFor={`add-${cohort.id}`}
                                                    error={errors.user_id}
                                                    className="flex-1"
                                                >
                                                    <div className="flex gap-2">
                                                        <Select
                                                            id={`add-${cohort.id}`}
                                                            name="user_id"
                                                            required
                                                            disabled={full || available.length === 0}
                                                        >
                                                            <option value="">Choose a learner…</option>
                                                            {available.map((learner) => (
                                                                <option key={learner.id} value={learner.id}>
                                                                    {learner.name} ({learner.email})
                                                                </option>
                                                            ))}
                                                        </Select>
                                                        <Button type="submit" disabled={processing || full}>
                                                            Add
                                                        </Button>
                                                    </div>
                                                </Field>
                                            )}
                                        </Form>
                                    </section>
                                    <section aria-label={`Edit ${cohort.name}`}>
                                        <h3 className="mb-2 text-sm font-semibold">Settings</h3>
                                        <Form
                                            action={`${base}/${cohort.id}`}
                                            method="put"
                                            transform={transform}
                                            className="grid gap-3 sm:grid-cols-2"
                                            options={{ preserveScroll: true }}
                                        >
                                            {({ errors, processing }) => (
                                                <>
                                                    <CohortFields
                                                        cohort={cohort}
                                                        errors={errors}
                                                        prefix={`cohort-${cohort.id}`}
                                                    />
                                                    <div className="sm:col-span-2">
                                                        <Button
                                                            type="submit"
                                                            size="sm"
                                                            variant="outline"
                                                            disabled={processing}
                                                        >
                                                            Save cohort
                                                        </Button>
                                                    </div>
                                                </>
                                            )}
                                        </Form>
                                    </section>
                                </CardContent>
                            </Card>
                        );
                    })}
                </div>
            )}
        </AppLayout>
    );
}
