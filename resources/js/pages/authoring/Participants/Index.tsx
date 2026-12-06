import { Form, Link, router } from '@inertiajs/react';
import { Search, UserPlus, Users } from 'lucide-react';
import { useState } from 'react';

import { CourseNav } from '@/components/authoring/course-nav';
import { Pagination } from '@/components/authoring/pagination';
import type { Course, Page } from '@/components/authoring/types';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, Select } from '@/components/ui/form';
import { EmptyState, Progress, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { cn, formatDate } from '@/lib/utils';

type EnrollmentStatus = 'active' | 'completed' | 'suspended' | 'refunded' | 'cancelled';

interface Participant {
    id: number;
    user_id: number;
    name: string;
    email: string;
    status: EnrollmentStatus;
    method: string;
    progress: number;
    due_at: string | null;
    completed_at: string | null;
    last_accessed_at: string | null;
    enrolled_at: string;
}

interface Props {
    course: Course;
    participants: Page<Participant>;
    filters: { status: EnrollmentStatus | null; q: string; group?: number | null };
    groups?: { id: number; name: string }[];
}

const statusBadge: Record<EnrollmentStatus, 'success' | 'default' | 'warning' | 'secondary' | 'destructive'> = {
    active: 'default',
    completed: 'success',
    suspended: 'warning',
    refunded: 'secondary',
    cancelled: 'destructive',
};

const statuses: (EnrollmentStatus | null)[] = [null, 'active', 'completed', 'suspended', 'cancelled'];

export default function Participants({ course, participants, filters, groups = [] }: Props) {
    const base = `/dashboard/courses/${course.slug}/participants`;
    const [editing, setEditing] = useState<number | null>(null);

    return (
        <AppLayout title={`${course.title} · Participants`}>
            <CourseNav course={course} />

            <div className="grid gap-6 lg:grid-cols-[1fr_18rem]">
                <div className="grid content-start gap-4">
                    <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
                        <nav aria-label="Filter by enrolment status" className="flex flex-wrap gap-1">
                            {statuses.map((status) => {
                                const active = (filters.status ?? null) === status;
                                const params = new URLSearchParams();
                                if (status) params.set('status', status);
                                if (filters.q) params.set('q', filters.q);
                                return (
                                    <Link
                                        key={status ?? 'all'}
                                        href={`${base}${params.toString() ? `?${params}` : ''}`}
                                        preserveState
                                        aria-current={active ? 'page' : undefined}
                                        className={cn(
                                            'rounded-md px-3 py-1.5 text-sm font-medium capitalize text-muted-foreground hover:bg-muted hover:text-foreground',
                                            active &&
                                                'bg-foreground text-background hover:bg-foreground hover:text-background',
                                        )}
                                    >
                                        {status ?? 'All'}
                                    </Link>
                                );
                            })}
                        </nav>
                        <Form
                            action={base}
                            method="get"
                            className="relative w-full sm:max-w-xs"
                            options={{ preserveState: true }}
                        >
                            <Search
                                className="pointer-events-none absolute top-3 left-3 h-4 w-4 text-muted-foreground"
                                aria-hidden="true"
                            />
                            {filters.status ? <input type="hidden" name="status" value={filters.status} /> : null}
                            {filters.group ? <input type="hidden" name="group" value={filters.group} /> : null}
                            <Input
                                type="search"
                                name="q"
                                defaultValue={filters.q}
                                placeholder="Name or email"
                                aria-label="Search participants"
                                className="pl-9"
                            />
                        </Form>
                    </div>

                    {groups.length ? (
                        <label className="flex items-center gap-2 text-sm">
                            <span className="text-muted-foreground">Group</span>
                            <select
                                className="h-9 rounded-md border border-input bg-card px-2 text-sm"
                                value={filters.group ?? ''}
                                onChange={(event) => {
                                    const params = new URLSearchParams();
                                    if (filters.status) params.set('status', filters.status);
                                    if (filters.q) params.set('q', filters.q);
                                    if (event.target.value) params.set('group', event.target.value);
                                    router.get(
                                        `${base}${params.toString() ? `?${params}` : ''}`,
                                        {},
                                        { preserveScroll: true },
                                    );
                                }}
                            >
                                <option value="">All participants</option>
                                {groups.map((group) => (
                                    <option key={group.id} value={group.id}>
                                        {group.name}
                                    </option>
                                ))}
                            </select>
                        </label>
                    ) : null}

                    {participants.data.length === 0 ? (
                        <EmptyState
                            icon={<Users className="h-8 w-8" />}
                            title="No participants"
                            description={
                                filters.q || filters.status
                                    ? 'No one matches these filters.'
                                    : 'Enrol learners manually or let them self-enrol once published.'
                            }
                        />
                    ) : (
                        <>
                            <Table>
                                <thead>
                                    <tr>
                                        <Th>Learner</Th>
                                        <Th>Status</Th>
                                        <Th className="w-40">Progress</Th>
                                        <Th className="hidden md:table-cell">Due</Th>
                                        <Th className="hidden lg:table-cell">Last active</Th>
                                        <Th>
                                            <span className="sr-only">Actions</span>
                                        </Th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {participants.data.map((participant) => (
                                        <tr key={participant.id}>
                                            <Td>
                                                <div className="font-medium">{participant.name}</div>
                                                <div className="text-xs text-muted-foreground">{participant.email}</div>
                                                <div className="text-xs text-muted-foreground">
                                                    {participant.method} · since {formatDate(participant.enrolled_at)}
                                                </div>
                                            </Td>
                                            <Td>
                                                <Badge variant={statusBadge[participant.status]} className="capitalize">
                                                    {participant.status}
                                                </Badge>
                                            </Td>
                                            <Td>
                                                <div className="flex items-center gap-2">
                                                    <Progress
                                                        value={participant.progress}
                                                        label={`${participant.name} progress`}
                                                    />
                                                    <span className="text-xs tabular-nums">
                                                        {participant.progress}%
                                                    </span>
                                                </div>
                                            </Td>
                                            <Td className="hidden md:table-cell">{formatDate(participant.due_at)}</Td>
                                            <Td className="hidden lg:table-cell">
                                                {formatDate(participant.last_accessed_at)}
                                            </Td>
                                            <Td className="text-right">
                                                {editing === participant.id ? (
                                                    <Form
                                                        action={`${base}/${participant.id}`}
                                                        method="put"
                                                        className="grid min-w-48 gap-2 text-left"
                                                        options={{ preserveScroll: true }}
                                                        onSuccess={() => setEditing(null)}
                                                    >
                                                        {({ errors, processing }) => (
                                                            <>
                                                                <Field
                                                                    label="Status"
                                                                    htmlFor={`status-${participant.id}`}
                                                                    error={errors.status}
                                                                >
                                                                    <Select
                                                                        id={`status-${participant.id}`}
                                                                        name="status"
                                                                        defaultValue={
                                                                            participant.status === 'completed'
                                                                                ? 'active'
                                                                                : participant.status === 'refunded'
                                                                                  ? 'cancelled'
                                                                                  : participant.status
                                                                        }
                                                                    >
                                                                        <option value="active">Active</option>
                                                                        <option value="suspended">Suspended</option>
                                                                        <option value="cancelled">Unenrolled</option>
                                                                    </Select>
                                                                </Field>
                                                                <Field
                                                                    label="Due date"
                                                                    htmlFor={`due-${participant.id}`}
                                                                    error={errors.due_on}
                                                                >
                                                                    <Input
                                                                        id={`due-${participant.id}`}
                                                                        name="due_on"
                                                                        type="date"
                                                                        defaultValue={
                                                                            participant.due_at?.slice(0, 10) ?? ''
                                                                        }
                                                                    />
                                                                </Field>
                                                                <div className="flex gap-2">
                                                                    <Button
                                                                        type="submit"
                                                                        size="sm"
                                                                        disabled={processing}
                                                                    >
                                                                        Save
                                                                    </Button>
                                                                    <Button
                                                                        size="sm"
                                                                        variant="ghost"
                                                                        onClick={() => setEditing(null)}
                                                                    >
                                                                        Cancel
                                                                    </Button>
                                                                </div>
                                                            </>
                                                        )}
                                                    </Form>
                                                ) : null}
                                                {editing === participant.id ? (
                                                    <Form
                                                        action={`${base}/${participant.id}/progress-reset`}
                                                        method="post"
                                                        className="mt-2 text-left"
                                                        options={{ preserveScroll: true }}
                                                        onBefore={() =>
                                                            window.confirm(
                                                                `Reset ${participant.name}'s progress? Their completion is cleared and any certificate is revoked.`,
                                                            )
                                                        }
                                                        onSuccess={() => setEditing(null)}
                                                    >
                                                        {({ processing }) => (
                                                            <Button
                                                                type="submit"
                                                                size="sm"
                                                                variant="outline"
                                                                disabled={processing}
                                                            >
                                                                Reset progress
                                                            </Button>
                                                        )}
                                                    </Form>
                                                ) : (
                                                    <Button
                                                        size="sm"
                                                        variant="ghost"
                                                        onClick={() => setEditing(participant.id)}
                                                        aria-label={`Manage ${participant.name}`}
                                                    >
                                                        Manage
                                                    </Button>
                                                )}
                                            </Td>
                                        </tr>
                                    ))}
                                </tbody>
                            </Table>
                            <Pagination links={participants.links} />
                        </>
                    )}
                </div>

                <aside>
                    <Card>
                        <CardHeader>
                            <CardTitle className="flex items-center gap-2 text-base">
                                <UserPlus className="h-4 w-4" aria-hidden="true" /> Enrol a learner
                            </CardTitle>
                        </CardHeader>
                        <CardContent>
                            <Form
                                action={base}
                                method="post"
                                className="grid gap-3"
                                resetOnSuccess
                                options={{ preserveScroll: true }}
                            >
                                {({ errors, processing }) => (
                                    <>
                                        <Field
                                            label="Email"
                                            htmlFor="enrol-email"
                                            error={errors.email}
                                            hint="The learner must already have an account."
                                        >
                                            <Input
                                                id="enrol-email"
                                                name="email"
                                                type="email"
                                                required
                                                autoComplete="off"
                                            />
                                        </Field>
                                        <Field label="Due date (optional)" htmlFor="enrol-due" error={errors.due_on}>
                                            <Input id="enrol-due" name="due_on" type="date" />
                                        </Field>
                                        <Button type="submit" disabled={processing}>
                                            {processing ? 'Enrolling…' : 'Enrol'}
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
