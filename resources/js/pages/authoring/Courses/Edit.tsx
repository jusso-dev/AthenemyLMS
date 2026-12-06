import { Form, usePage } from '@inertiajs/react';
import { Archive, Copy, Download, EyeOff, LibraryBig, Rocket, RotateCcw, Trash2, UsersRound } from 'lucide-react';

import { AssignmentFields, type CohortOption } from '@/components/authoring/assignment-fields';
import { CourseForm } from '@/components/authoring/course-form';
import { CourseNav } from '@/components/authoring/course-nav';
import { ReadinessPanel } from '@/components/authoring/readiness-panel';
import type { CategoryOption, Course, OrganizationOption, Readiness } from '@/components/authoring/types';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, InputError } from '@/components/ui/form';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';
import type { SharedProps } from '@/types';

interface LifecycleEvent {
    id: number;
    action: string;
    from_status: string | null;
    to_status: string | null;
    created_at: string;
}

interface Props {
    course: Course;
    enrollment_key: string | null;
    organizations: OrganizationOption[];
    categories: CategoryOption[];
    readiness: Readiness;
    deletion_blocker: string | null;
    history: LifecycleEvent[];
    template_update: number | null;
    cohorts: CohortOption[];
}

export default function EditCourse({
    course,
    enrollment_key,
    organizations,
    categories,
    readiness,
    deletion_blocker,
    history,
    template_update,
    cohorts,
}: Props) {
    const { errors } = usePage<SharedProps>().props;
    const base = `/dashboard/courses/${course.slug}`;

    return (
        <AppLayout title={`${course.title} · Settings`}>
            <CourseNav course={course} />

            <div className="grid gap-6 lg:grid-cols-[1fr_20rem]">
                <CourseForm
                    action={base}
                    method="put"
                    course={course}
                    enrollmentKey={enrollment_key}
                    organizations={organizations}
                    categories={categories}
                    submitLabel="Save settings"
                />

                <aside className="grid content-start gap-6">
                    <Card>
                        <CardHeader>
                            <CardTitle>Publishing</CardTitle>
                            <CardDescription>
                                {course.status === 'published'
                                    ? `Live since ${formatDateTime(course.published_at)}.`
                                    : course.status === 'archived'
                                      ? 'Archived courses are hidden and stop auto-enrolment.'
                                      : 'Complete the required items to publish.'}
                            </CardDescription>
                        </CardHeader>
                        <CardContent className="grid gap-4">
                            <ReadinessPanel readiness={readiness} />
                            <InputError message={errors.publish} />
                            <div className="flex flex-wrap gap-2">
                                {course.status === 'draft' ? (
                                    <Form
                                        action={`${base}/publication`}
                                        method="post"
                                        options={{ preserveScroll: true }}
                                    >
                                        {({ processing }) => (
                                            <Button
                                                type="submit"
                                                variant="gold"
                                                disabled={processing || !readiness.can_publish}
                                            >
                                                <Rocket className="h-4 w-4" aria-hidden="true" /> Publish
                                            </Button>
                                        )}
                                    </Form>
                                ) : null}
                                {course.status === 'published' ? (
                                    <Form
                                        action={`${base}/publication`}
                                        method="delete"
                                        options={{ preserveScroll: true }}
                                    >
                                        {({ processing }) => (
                                            <Button type="submit" variant="outline" disabled={processing}>
                                                <EyeOff className="h-4 w-4" aria-hidden="true" /> Unpublish
                                            </Button>
                                        )}
                                    </Form>
                                ) : null}
                                {course.status === 'archived' ? (
                                    <Form action={`${base}/archive`} method="delete" options={{ preserveScroll: true }}>
                                        {({ processing }) => (
                                            <Button type="submit" variant="outline" disabled={processing}>
                                                <RotateCcw className="h-4 w-4" aria-hidden="true" /> Restore as draft
                                            </Button>
                                        )}
                                    </Form>
                                ) : (
                                    <Form
                                        action={`${base}/archive`}
                                        method="post"
                                        options={{ preserveScroll: true }}
                                        onBefore={() =>
                                            confirm(
                                                'Archive this course? It leaves the catalogue but keeps learner records.',
                                            )
                                        }
                                    >
                                        {({ processing }) => (
                                            <Button type="submit" variant="outline" disabled={processing}>
                                                <Archive className="h-4 w-4" aria-hidden="true" /> Archive
                                            </Button>
                                        )}
                                    </Form>
                                )}
                            </div>
                        </CardContent>
                    </Card>

                    {course.organization_id ? (
                        <Card>
                            <CardHeader>
                                <CardTitle className="flex items-center gap-2">
                                    <UsersRound className="h-4 w-4 text-gold" aria-hidden="true" /> Assignment
                                </CardTitle>
                                <CardDescription>Make this course required for some or all members.</CardDescription>
                            </CardHeader>
                            <CardContent>
                                <Form
                                    action={`${base}/assignment`}
                                    method="put"
                                    className="grid gap-3"
                                    options={{ preserveScroll: true }}
                                >
                                    {({ errors: formErrors, processing }) => (
                                        <>
                                            <AssignmentFields
                                                prefix="assignment"
                                                cohorts={cohorts}
                                                errors={formErrors}
                                                defaults={{
                                                    required: course.required_for_members,
                                                    auto_enroll_members: course.auto_enroll_members,
                                                    auto_enroll_future_members: course.auto_enroll_future_members,
                                                    target_roles: course.target_roles,
                                                    target_cohort_ids: course.target_cohort_ids,
                                                    due_days: course.required_due_days,
                                                }}
                                            />
                                            <Button type="submit" size="sm" disabled={processing}>
                                                Save assignment
                                            </Button>
                                        </>
                                    )}
                                </Form>
                            </CardContent>
                        </Card>
                    ) : null}

                    {course.source_template_id ? (
                        <Card>
                            <CardHeader>
                                <CardTitle className="flex items-center gap-2">
                                    <LibraryBig className="h-4 w-4 text-gold" aria-hidden="true" /> Library template
                                </CardTitle>
                                <CardDescription>
                                    {template_update
                                        ? `Template version ${template_update} is available (this course is on v${course.source_template_version ?? 1}).`
                                        : `Based on template version ${course.source_template_version ?? 1}.`}
                                </CardDescription>
                            </CardHeader>
                            <CardContent>
                                <LinkButton href={`${base}/template-reset`} variant="outline" size="sm">
                                    Reset from template…
                                </LinkButton>
                            </CardContent>
                        </Card>
                    ) : null}

                    <Card>
                        <CardHeader>
                            <CardTitle>Copy & move</CardTitle>
                        </CardHeader>
                        <CardContent className="flex flex-wrap gap-2">
                            <Form action={`${base}/duplicates`} method="post">
                                {({ processing }) => (
                                    <Button type="submit" variant="outline" size="sm" disabled={processing}>
                                        <Copy className="h-4 w-4" aria-hidden="true" /> Duplicate
                                    </Button>
                                )}
                            </Form>
                            <a
                                href={`${base}/export`}
                                className="inline-flex h-8 items-center gap-2 rounded-md border bg-card px-3 text-xs font-medium hover:bg-muted"
                            >
                                <Download className="h-4 w-4" aria-hidden="true" /> Export JSON
                            </a>
                            <LinkButton href={`${base}/backups`} variant="outline" size="sm">
                                Backups
                            </LinkButton>
                            <LinkButton href={`${base}/lti`} variant="outline" size="sm">
                                External tools
                            </LinkButton>
                            <LinkButton href={`${base}/participation`} variant="outline" size="sm">
                                Participation
                            </LinkButton>
                        </CardContent>
                    </Card>

                    {history.length > 0 ? (
                        <Card>
                            <CardHeader>
                                <CardTitle>History</CardTitle>
                            </CardHeader>
                            <CardContent>
                                <ol className="grid gap-2 text-sm">
                                    {history.map((event) => (
                                        <li key={event.id} className="flex justify-between gap-3">
                                            <span className="capitalize">{event.action.replaceAll('_', ' ')}</span>
                                            <time className="text-muted-foreground" dateTime={event.created_at}>
                                                {formatDateTime(event.created_at)}
                                            </time>
                                        </li>
                                    ))}
                                </ol>
                            </CardContent>
                        </Card>
                    ) : null}

                    <Card className="border-destructive/40">
                        <CardHeader>
                            <CardTitle className="text-destructive">Delete course</CardTitle>
                            <CardDescription>
                                {deletion_blocker ??
                                    'Permanently removes this draft and its outline. This cannot be undone.'}
                            </CardDescription>
                        </CardHeader>
                        {deletion_blocker ? null : (
                            <CardContent>
                                <Form action={base} method="delete" className="grid gap-3">
                                    {({ errors, processing }) => (
                                        <>
                                            <Field
                                                label={`Type “${course.title}” to confirm`}
                                                htmlFor="confirm_title"
                                                error={errors.confirm_title}
                                            >
                                                <Input
                                                    id="confirm_title"
                                                    name="confirm_title"
                                                    autoComplete="off"
                                                    required
                                                />
                                            </Field>
                                            <Button type="submit" variant="destructive" size="sm" disabled={processing}>
                                                <Trash2 className="h-4 w-4" aria-hidden="true" /> Delete permanently
                                            </Button>
                                        </>
                                    )}
                                </Form>
                            </CardContent>
                        )}
                    </Card>
                </aside>
            </div>
        </AppLayout>
    );
}
