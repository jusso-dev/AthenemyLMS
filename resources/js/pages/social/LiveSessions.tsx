import { Form, Link, router } from '@inertiajs/react';
import { Trash2, Video } from 'lucide-react';

import { CourseManageTabs, fromLocalInput, toLocalInput, type CourseRef } from '@/components/social/course-tabs';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, Select } from '@/components/ui/form';
import { EmptyState, PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface LiveSession {
    id: number;
    title: string;
    provider_url: string;
    starts_at: string;
    duration_minutes: number;
    recording_url: string | null;
    status: 'scheduled' | 'cancelled' | 'completed';
    cohort_id: number | null;
}

interface Props {
    course: CourseRef;
    sessions: LiveSession[];
    cohorts: { id: number; name: string }[];
}

const transform = (data: Record<string, unknown>) => ({
    ...data,
    starts_at: fromLocalInput(data.starts_at as FormDataEntryValue | null),
});

function SessionFields({
    session,
    cohorts,
    errors,
    prefix,
}: {
    session?: LiveSession;
    cohorts: Props['cohorts'];
    errors: Record<string, string>;
    prefix: string;
}) {
    return (
        <>
            <Field label="Title" htmlFor={`${prefix}-title`} error={errors.title}>
                <Input id={`${prefix}-title`} name="title" defaultValue={session?.title} maxLength={200} required />
            </Field>
            <Field
                label="Meeting link"
                htmlFor={`${prefix}-url`}
                error={errors.provider_url}
                hint="Zoom, Google Meet, Jitsi, or Teams (https)."
            >
                <Input
                    id={`${prefix}-url`}
                    name="provider_url"
                    type="url"
                    defaultValue={session?.provider_url}
                    required
                />
            </Field>
            <Field label="Starts" htmlFor={`${prefix}-starts`} error={errors.starts_at}>
                <Input
                    id={`${prefix}-starts`}
                    name="starts_at"
                    type="datetime-local"
                    defaultValue={toLocalInput(session?.starts_at)}
                    required
                />
            </Field>
            <Field label="Duration (minutes)" htmlFor={`${prefix}-duration`} error={errors.duration_minutes}>
                <Input
                    id={`${prefix}-duration`}
                    name="duration_minutes"
                    type="number"
                    min={5}
                    max={1440}
                    defaultValue={session?.duration_minutes ?? 60}
                    required
                />
            </Field>
            <Field label="Cohort" htmlFor={`${prefix}-cohort`} error={errors.cohort_id}>
                <Select id={`${prefix}-cohort`} name="cohort_id" defaultValue={session?.cohort_id ?? ''}>
                    <option value="">Everyone in the course</option>
                    {cohorts.map((cohort) => (
                        <option key={cohort.id} value={cohort.id}>
                            {cohort.name}
                        </option>
                    ))}
                </Select>
            </Field>
            <Field label="Status" htmlFor={`${prefix}-status`} error={errors.status}>
                <Select id={`${prefix}-status`} name="status" defaultValue={session?.status ?? 'scheduled'}>
                    <option value="scheduled">Scheduled</option>
                    <option value="completed">Completed</option>
                    <option value="cancelled">Cancelled</option>
                </Select>
            </Field>
            <Field
                label="Recording link"
                htmlFor={`${prefix}-recording`}
                error={errors.recording_url}
                className="md:col-span-2"
            >
                <Input
                    id={`${prefix}-recording`}
                    name="recording_url"
                    type="url"
                    defaultValue={session?.recording_url ?? ''}
                />
            </Field>
        </>
    );
}

export default function LiveSessions({ course, sessions, cohorts }: Props) {
    const base = `/dashboard/courses/${course.slug}/live-sessions`;

    return (
        <AppLayout title={`${course.title} · Live sessions`}>
            <PageHeader
                eyebrow={course.title}
                title="Live sessions"
                description="Schedule live classes and share recordings."
            />
            <CourseManageTabs course={course} />

            <Card className="mb-6">
                <CardHeader>
                    <CardTitle>Schedule a session</CardTitle>
                </CardHeader>
                <CardContent>
                    <Form
                        action={base}
                        method="post"
                        transform={transform}
                        className="grid gap-3 md:grid-cols-4"
                        resetOnSuccess
                    >
                        {({ errors, processing }) => (
                            <>
                                <SessionFields cohorts={cohorts} errors={errors} prefix="new" />
                                <div className="md:col-span-4">
                                    <Button type="submit" disabled={processing}>
                                        Schedule
                                    </Button>
                                </div>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>

            {sessions.length === 0 ? (
                <EmptyState icon={<Video className="h-8 w-8" />} title="No live sessions yet" />
            ) : (
                <div className="grid gap-4">
                    {sessions.map((session) => (
                        <Card key={session.id}>
                            <CardHeader className="flex-row flex-wrap items-start justify-between gap-2">
                                <div>
                                    <CardTitle>{session.title}</CardTitle>
                                    <CardDescription>
                                        {formatDateTime(session.starts_at)} · {session.duration_minutes} min
                                    </CardDescription>
                                </div>
                                <div className="flex items-center gap-2">
                                    <Badge
                                        variant={session.status === 'scheduled' ? 'default' : 'secondary'}
                                        className="capitalize"
                                    >
                                        {session.status}
                                    </Badge>
                                    <Link
                                        href={`${base}/${session.id}/attendances`}
                                        className="text-sm font-medium text-primary hover:underline"
                                    >
                                        Attendance<span className="sr-only"> for {session.title}</span>
                                    </Link>
                                    <Button
                                        variant="ghost"
                                        size="icon"
                                        aria-label={`Delete ${session.title}`}
                                        onClick={() => {
                                            if (confirm(`Delete "${session.title}"?`))
                                                router.delete(`${base}/${session.id}`, { preserveScroll: true });
                                        }}
                                    >
                                        <Trash2 className="h-4 w-4" />
                                    </Button>
                                </div>
                            </CardHeader>
                            <CardContent>
                                <details>
                                    <summary className="cursor-pointer text-sm text-primary">Edit session</summary>
                                    <Form
                                        action={`${base}/${session.id}`}
                                        method="put"
                                        transform={transform}
                                        className="mt-3 grid gap-3 md:grid-cols-4"
                                        options={{ preserveScroll: true }}
                                    >
                                        {({ errors, processing }) => (
                                            <>
                                                <SessionFields
                                                    session={session}
                                                    cohorts={cohorts}
                                                    errors={errors}
                                                    prefix={`session-${session.id}`}
                                                />
                                                <div className="md:col-span-4">
                                                    <Button
                                                        type="submit"
                                                        size="sm"
                                                        variant="outline"
                                                        disabled={processing}
                                                    >
                                                        Save session
                                                    </Button>
                                                </div>
                                            </>
                                        )}
                                    </Form>
                                </details>
                            </CardContent>
                        </Card>
                    ))}
                </div>
            )}
        </AppLayout>
    );
}
