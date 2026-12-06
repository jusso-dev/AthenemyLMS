import { Form, Link, router } from '@inertiajs/react';
import { Bell, CheckCircle2, Lock, MessagesSquare, Pin, Search, Users } from 'lucide-react';

import { CourseLearnTabs, CourseManageTabs, type CourseRef } from '@/components/social/course-tabs';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, Label, Select, Textarea } from '@/components/ui/form';
import { EmptyState, PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface ThreadRow {
    id: number;
    title: string;
    pinned: boolean;
    locked: boolean;
    lesson_id: number | null;
    lesson_title: string | null;
    cohort_id: number | null;
    cohort_name: string | null;
    group_id: number | null;
    group_name: string | null;
    author_name: string;
    replies: number;
    answered: boolean;
    unread: number;
    following: boolean;
    last_post_at: string | null;
    created_at: string;
}

interface Props {
    course: CourseRef;
    threads: ThreadRow[];
    lessons: { id: number; title: string; section_title: string }[];
    cohorts: { id: number; name: string }[];
    lesson_filter: number | null;
    cohort_filter: number | null;
    group_filter: number | null;
    group_scope: {
        mode: 'none' | 'separate' | 'visible';
        readable: number[] | null;
        postable: number[] | null;
        choices: { id: number; name: string; mine: boolean }[];
    };
    search: string;
    membership: { learner: boolean; manager: boolean };
}

export default function Discussions({
    course,
    threads,
    lessons,
    cohorts,
    lesson_filter,
    cohort_filter,
    group_filter,
    group_scope,
    search,
    membership,
}: Props) {
    const base = `/learn/${course.slug}/discussions`;
    const grouped = group_scope.mode !== 'none' && group_scope.choices.length > 0;
    const postGroups = group_scope.choices.filter(
        (group) => group_scope.postable === null || group_scope.postable.includes(group.id),
    );
    const filters = (next: Record<string, string | number | null>) => {
        const query = { lesson: lesson_filter, cohort: cohort_filter, group: group_filter, q: search || null, ...next };
        return Object.fromEntries(Object.entries(query).filter(([, value]) => value !== null && value !== ''));
    };

    return (
        <AppLayout title={`${course.title} · Discussions`}>
            <PageHeader
                eyebrow={course.title}
                title="Discussions"
                description="Ask questions, share ideas, and help each other."
            />
            {membership.manager ? <CourseManageTabs course={course} /> : <CourseLearnTabs course={course} />}

            <div className="grid gap-6 lg:grid-cols-[1fr_22rem]">
                <section aria-labelledby="threads-heading" className="grid content-start gap-3">
                    <div className="flex flex-wrap items-end justify-between gap-3">
                        <h2 id="threads-heading" className="font-serif text-lg font-semibold">
                            Threads
                        </h2>
                        <form
                            role="search"
                            className="grid gap-1"
                            onSubmit={(event) => {
                                event.preventDefault();
                                const q = new FormData(event.currentTarget).get('q');
                                router.get(base, filters({ q: typeof q === 'string' ? q : null }), {
                                    preserveScroll: true,
                                });
                            }}
                        >
                            <Label htmlFor="forum-search">Search this forum</Label>
                            <div className="flex gap-2">
                                <Input
                                    id="forum-search"
                                    name="q"
                                    type="search"
                                    defaultValue={search}
                                    className="w-56"
                                />
                                <Button type="submit" variant="outline" aria-label="Search">
                                    <Search className="h-4 w-4" />
                                </Button>
                            </div>
                        </form>
                        {grouped ? (
                            <div className="grid gap-1">
                                <Label htmlFor="group-filter">Group</Label>
                                <Select
                                    id="group-filter"
                                    value={group_filter ?? ''}
                                    onChange={(event) =>
                                        router.get(base, filters({ group: event.target.value || null }), {
                                            preserveScroll: true,
                                        })
                                    }
                                    className="w-48"
                                >
                                    <option value="">
                                        {group_scope.mode === 'separate' && group_scope.readable !== null
                                            ? 'My groups'
                                            : 'All groups'}
                                    </option>
                                    {group_scope.choices.map((group) => (
                                        <option key={group.id} value={group.id}>
                                            {group.name}
                                        </option>
                                    ))}
                                </Select>
                            </div>
                        ) : null}
                        {cohorts.length ? (
                            <div className="grid gap-1">
                                <Label htmlFor="cohort-filter">Cohort</Label>
                                <Select
                                    id="cohort-filter"
                                    value={cohort_filter ?? ''}
                                    onChange={(event) =>
                                        router.get(base, filters({ cohort: event.target.value || null }), {
                                            preserveScroll: true,
                                        })
                                    }
                                    className="w-48"
                                >
                                    <option value="">All discussions</option>
                                    {cohorts.map((cohort) => (
                                        <option key={cohort.id} value={cohort.id}>
                                            {cohort.name}
                                        </option>
                                    ))}
                                </Select>
                            </div>
                        ) : null}
                        <div className="grid gap-1">
                            <Label htmlFor="lesson-filter">Filter by lesson</Label>
                            <Select
                                id="lesson-filter"
                                value={lesson_filter ?? ''}
                                onChange={(event) =>
                                    router.get(base, filters({ lesson: event.target.value || null }), {
                                        preserveScroll: true,
                                    })
                                }
                                className="w-64"
                            >
                                <option value="">All threads</option>
                                {lessons.map((lesson) => (
                                    <option key={lesson.id} value={lesson.id}>
                                        {lesson.title}
                                    </option>
                                ))}
                            </Select>
                        </div>
                    </div>

                    {threads.length === 0 ? (
                        <EmptyState
                            icon={<MessagesSquare className="h-8 w-8" />}
                            title={search ? 'No matching threads' : 'No threads yet'}
                            description={search ? 'Try a different search.' : 'Start the first conversation.'}
                        />
                    ) : (
                        <ul className="divide-y rounded-lg border bg-card">
                            {threads.map((thread) => (
                                <li key={thread.id} className="flex flex-wrap items-start justify-between gap-3 p-4">
                                    <div className="min-w-0">
                                        <Link
                                            href={`${base}/${thread.id}`}
                                            className={
                                                thread.unread > 0
                                                    ? 'font-semibold hover:underline'
                                                    : 'font-medium hover:underline'
                                            }
                                        >
                                            {thread.title}
                                        </Link>
                                        {thread.unread > 0 ? (
                                            <Badge variant="gold" className="ml-2" data-testid="unread-badge">
                                                {thread.unread} new<span className="sr-only"> unread posts</span>
                                            </Badge>
                                        ) : null}
                                        <div className="mt-1 flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
                                            <span>by {thread.author_name}</span>
                                            {thread.lesson_title ? <span>· {thread.lesson_title}</span> : null}
                                            {thread.group_name ? (
                                                <span className="inline-flex items-center gap-1">
                                                    · <Users className="h-3 w-3" aria-hidden="true" />{' '}
                                                    {thread.group_name}
                                                </span>
                                            ) : null}
                                            {thread.cohort_name ? (
                                                <span className="inline-flex items-center gap-1">
                                                    · <Users className="h-3 w-3" aria-hidden="true" />{' '}
                                                    {thread.cohort_name} only
                                                </span>
                                            ) : null}
                                            {thread.following ? (
                                                <span className="inline-flex items-center gap-1">
                                                    · <Bell className="h-3 w-3" aria-hidden="true" /> Following
                                                </span>
                                            ) : null}
                                            <span>
                                                · last activity{' '}
                                                {formatDateTime(thread.last_post_at ?? thread.created_at)}
                                            </span>
                                        </div>
                                    </div>
                                    <div className="flex flex-wrap items-center gap-2">
                                        {thread.pinned ? (
                                            <Badge variant="gold">
                                                <Pin className="mr-1 h-3 w-3" aria-hidden="true" /> Pinned
                                            </Badge>
                                        ) : null}
                                        {thread.locked ? (
                                            <Badge variant="secondary">
                                                <Lock className="mr-1 h-3 w-3" aria-hidden="true" /> Locked
                                            </Badge>
                                        ) : null}
                                        {thread.answered ? (
                                            <Badge variant="success">
                                                <CheckCircle2 className="mr-1 h-3 w-3" aria-hidden="true" /> Answered
                                            </Badge>
                                        ) : null}
                                        <span className="text-sm text-muted-foreground tabular-nums">
                                            {thread.replies} {thread.replies === 1 ? 'reply' : 'replies'}
                                        </span>
                                    </div>
                                </li>
                            ))}
                        </ul>
                    )}
                </section>

                <Card className="h-fit">
                    <CardHeader>
                        <CardTitle>Start a thread</CardTitle>
                    </CardHeader>
                    <CardContent>
                        <Form action={base} method="post" className="grid gap-3">
                            {({ errors, processing }) => (
                                <>
                                    <Field label="Title" htmlFor="title" error={errors.title}>
                                        <Input id="title" name="title" maxLength={200} required />
                                    </Field>
                                    <Field label="Lesson (optional)" htmlFor="lesson_id" error={errors.lesson_id}>
                                        <Select id="lesson_id" name="lesson_id" defaultValue={lesson_filter ?? ''}>
                                            <option value="">General</option>
                                            {lessons.map((lesson) => (
                                                <option key={lesson.id} value={lesson.id}>
                                                    {lesson.section_title} — {lesson.title}
                                                </option>
                                            ))}
                                        </Select>
                                    </Field>
                                    {grouped && postGroups.length ? (
                                        <Field
                                            label="Group"
                                            htmlFor="group_id"
                                            error={(errors as Record<string, string | undefined>).group_id}
                                        >
                                            <Select
                                                id="group_id"
                                                name="group_id"
                                                defaultValue={
                                                    group_filter ??
                                                    (group_scope.postable === null ? '' : postGroups[0]?.id)
                                                }
                                            >
                                                {group_scope.postable === null ? (
                                                    <option value="">All participants</option>
                                                ) : null}
                                                {postGroups.map((group) => (
                                                    <option key={group.id} value={group.id}>
                                                        {group.name}
                                                    </option>
                                                ))}
                                            </Select>
                                        </Field>
                                    ) : null}
                                    {cohorts.length ? (
                                        <Field
                                            label="Visible to"
                                            htmlFor="cohort_id"
                                            error={(errors as Record<string, string | undefined>).cohort_id}
                                        >
                                            <Select id="cohort_id" name="cohort_id" defaultValue={cohort_filter ?? ''}>
                                                <option value="">Everyone in the course</option>
                                                {cohorts.map((cohort) => (
                                                    <option key={cohort.id} value={cohort.id}>
                                                        {cohort.name} only
                                                    </option>
                                                ))}
                                            </Select>
                                        </Field>
                                    ) : null}
                                    <Field
                                        label="Message"
                                        htmlFor="body"
                                        error={errors.body}
                                        hint="Markdown supported. Mention someone with @name."
                                    >
                                        <Textarea id="body" name="body" rows={6} required />
                                    </Field>
                                    <Button type="submit" disabled={processing}>
                                        Post thread
                                    </Button>
                                </>
                            )}
                        </Form>
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
