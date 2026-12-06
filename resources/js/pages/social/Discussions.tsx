import { Form, Link, router } from '@inertiajs/react';
import { CheckCircle2, Lock, MessagesSquare, Pin } from 'lucide-react';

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
    author_name: string;
    replies: number;
    answered: boolean;
    last_post_at: string | null;
    created_at: string;
}

interface Props {
    course: CourseRef;
    threads: ThreadRow[];
    lessons: { id: number; title: string; section_title: string }[];
    lesson_filter: number | null;
    membership: { learner: boolean; manager: boolean };
}

export default function Discussions({ course, threads, lessons, lesson_filter, membership }: Props) {
    const base = `/learn/${course.slug}/discussions`;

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
                        <h2 id="threads-heading" className="text-lg font-semibold">
                            Threads
                        </h2>
                        <div className="grid gap-1">
                            <Label htmlFor="lesson-filter">Filter by lesson</Label>
                            <Select
                                id="lesson-filter"
                                value={lesson_filter ?? ''}
                                onChange={(event) =>
                                    router.get(base, event.target.value ? { lesson: event.target.value } : {}, {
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
                            title="No threads yet"
                            description="Start the first conversation."
                        />
                    ) : (
                        <ul className="divide-y rounded-lg border bg-card">
                            {threads.map((thread) => (
                                <li key={thread.id} className="flex flex-wrap items-start justify-between gap-3 p-4">
                                    <div className="min-w-0">
                                        <Link href={`${base}/${thread.id}`} className="font-medium hover:underline">
                                            {thread.title}
                                        </Link>
                                        <div className="mt-1 flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
                                            <span>by {thread.author_name}</span>
                                            {thread.lesson_title ? <span>· {thread.lesson_title}</span> : null}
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
                                    <Field
                                        label="Message"
                                        htmlFor="body"
                                        error={errors.body}
                                        hint="Markdown supported."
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
