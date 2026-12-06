import { usePage } from '@inertiajs/react';
import { ArrowRight, BookOpen, GraduationCap, Users } from 'lucide-react';

import { LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { EmptyState, PageHeader, Progress, Stat } from '@/components/ui/misc';
import { Badge } from '@/components/ui/badge';
import AppLayout from '@/layouts/app-layout';
import { formatDate } from '@/lib/utils';
import type { SharedProps } from '@/types';

interface LearningCard {
    course_id: number;
    title: string;
    slug: string;
    thumbnail_url: string | null;
    status: 'active' | 'completed';
    progress: number;
    due_at: string | null;
}

interface Props {
    learning: LearningCard[];
    teaching: { courses: number; published: number; learners: number } | null;
}

export default function Dashboard({ learning, teaching }: Props) {
    const { auth } = usePage<SharedProps>().props;

    return (
        <AppLayout title="Dashboard">
            <PageHeader
                eyebrow={`Welcome back, ${auth.user?.name.split(' ')[0] ?? ''}`}
                title="Dashboard"
                description="Pick up where you left off and see what needs attention."
                actions={
                    teaching ? (
                        <LinkButton href="/dashboard/courses/create">
                            Create course <ArrowRight className="h-4 w-4" />
                        </LinkButton>
                    ) : (
                        <LinkButton href="/courses" variant="outline">
                            Browse catalogue
                        </LinkButton>
                    )
                }
            />

            {teaching ? (
                <div className="mb-8 grid gap-4 sm:grid-cols-3">
                    <Stat label="Courses" value={teaching.courses} />
                    <Stat label="Published" value={teaching.published} />
                    <Stat label="Learners" value={teaching.learners} />
                </div>
            ) : null}

            <Card>
                <CardHeader className="flex-row items-center justify-between">
                    <CardTitle>Continue learning</CardTitle>
                    <LinkButton href="/dashboard/my-courses" variant="link" size="sm">
                        All my courses
                    </LinkButton>
                </CardHeader>
                <CardContent>
                    {learning.length === 0 ? (
                        <EmptyState
                            icon={<GraduationCap className="h-8 w-8" />}
                            title="You're not enrolled in anything yet"
                            description="Find a course in the catalogue to start learning."
                            action={
                                <LinkButton href="/courses" size="sm">
                                    Browse courses
                                </LinkButton>
                            }
                        />
                    ) : (
                        <ul className="divide-y">
                            {learning.map((item) => (
                                <li
                                    key={item.course_id}
                                    className="flex flex-col gap-3 py-4 sm:flex-row sm:items-center"
                                >
                                    <div className="flex h-12 w-12 shrink-0 items-center justify-center rounded-md bg-navy">
                                        <BookOpen className="h-5 w-5 text-gold" aria-hidden="true" />
                                    </div>
                                    <div className="min-w-0 flex-1">
                                        <div className="flex items-center gap-2">
                                            <span className="truncate font-medium">{item.title}</span>
                                            {item.status === 'completed' ? (
                                                <Badge variant="success">Completed</Badge>
                                            ) : null}
                                            {item.due_at && item.status !== 'completed' ? (
                                                <Badge variant="warning">Due {formatDate(item.due_at)}</Badge>
                                            ) : null}
                                        </div>
                                        <div className="mt-2 flex items-center gap-3">
                                            <Progress
                                                value={item.progress}
                                                label={`${item.title} progress`}
                                                className="max-w-xs"
                                            />
                                            <span className="text-xs text-muted-foreground tabular-nums">
                                                {item.progress}%
                                            </span>
                                        </div>
                                    </div>
                                    <LinkButton href={`/learn/${item.slug}`} size="sm" variant="outline">
                                        {item.progress > 0 ? 'Resume' : 'Start'}
                                    </LinkButton>
                                </li>
                            ))}
                        </ul>
                    )}
                </CardContent>
            </Card>

            {!teaching ? (
                <p className="mt-6 flex items-center gap-2 text-sm text-muted-foreground">
                    <Users className="h-4 w-4" aria-hidden="true" /> Want to teach? Ask an organisation admin to make
                    you an instructor.
                </p>
            ) : null}
        </AppLayout>
    );
}
