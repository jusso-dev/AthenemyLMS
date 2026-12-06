import { Link } from '@inertiajs/react';
import { Award, BookOpen, GraduationCap } from 'lucide-react';

import { Badge } from '@/components/ui/badge';
import { LinkButton } from '@/components/ui/button';
import { EmptyState, PageHeader, Progress } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { cn, formatDate } from '@/lib/utils';

type StatusFilter = 'in_progress' | 'completed';

interface MyCourse {
    id: number;
    title: string;
    slug: string;
    subtitle: string | null;
    thumbnail_url: string | null;
    status: 'active' | 'completed';
    progress: number;
    due_at: string | null;
    completed_at: string | null;
    last_accessed_at: string | null;
    certificate_number: string | null;
}

interface Props {
    courses: MyCourse[];
    filters: { status: StatusFilter | null };
    counts: { all: number; in_progress: number; completed: number };
}

const tabs: { label: string; value: StatusFilter | null; count: keyof Props['counts'] }[] = [
    { label: 'All', value: null, count: 'all' },
    { label: 'In progress', value: 'in_progress', count: 'in_progress' },
    { label: 'Completed', value: 'completed', count: 'completed' },
];

export default function MyCourses({ courses, filters, counts }: Props) {
    return (
        <AppLayout title="My courses">
            <PageHeader
                title="My courses"
                description="Everything you're enrolled in, most recently studied first."
                actions={
                    <LinkButton href="/courses" variant="outline">
                        Browse catalogue
                    </LinkButton>
                }
            />

            <nav
                aria-label="Filter courses"
                className="mb-6 -mx-4 flex gap-1 overflow-x-auto border-b px-4 sm:mx-0 sm:px-0"
            >
                {tabs.map((tab) => {
                    const active = filters.status === tab.value;
                    return (
                        <Link
                            key={tab.label}
                            href={tab.value ? `/dashboard/my-courses?status=${tab.value}` : '/dashboard/my-courses'}
                            preserveScroll
                            aria-current={active ? 'page' : undefined}
                            className={cn(
                                '-mb-px flex shrink-0 items-center gap-2 border-b-2 px-3 py-2.5 text-sm font-medium whitespace-nowrap focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none',
                                active
                                    ? 'border-gold text-foreground'
                                    : 'border-transparent text-muted-foreground hover:text-foreground',
                            )}
                        >
                            {tab.label}
                            <span className="rounded-full bg-muted px-1.5 text-xs tabular-nums">
                                {counts[tab.count]}
                            </span>
                        </Link>
                    );
                })}
            </nav>

            {courses.length === 0 ? (
                <EmptyState
                    icon={<GraduationCap className="h-8 w-8" />}
                    title={
                        filters.status === 'completed'
                            ? 'No completed courses yet'
                            : filters.status
                              ? 'Nothing in progress'
                              : "You're not enrolled in anything yet"
                    }
                    description="Find a course in the catalogue to start learning."
                    action={
                        <LinkButton href="/courses" size="sm">
                            Browse courses
                        </LinkButton>
                    }
                />
            ) : (
                <ul className="grid gap-4 md:grid-cols-2">
                    {courses.map((course) => (
                        <li
                            key={course.id}
                            className="flex flex-col overflow-hidden rounded-lg border bg-card sm:flex-row"
                        >
                            <div className="flex h-28 shrink-0 items-center justify-center bg-navy sm:h-auto sm:w-32">
                                {course.thumbnail_url ? (
                                    <img src={course.thumbnail_url} alt="" className="h-full w-full object-cover" />
                                ) : (
                                    <BookOpen className="h-8 w-8 text-gold" aria-hidden="true" />
                                )}
                            </div>
                            <div className="flex min-w-0 flex-1 flex-col gap-2 p-4">
                                <div className="flex flex-wrap items-center gap-2">
                                    <h2 className="truncate font-semibold">{course.title}</h2>
                                    {course.status === 'completed' ? <Badge variant="success">Completed</Badge> : null}
                                    {course.due_at && course.status !== 'completed' ? (
                                        <Badge variant="warning">Due {formatDate(course.due_at)}</Badge>
                                    ) : null}
                                </div>
                                <div className="flex items-center gap-3">
                                    <Progress value={course.progress} label={`${course.title} progress`} />
                                    <span className="text-xs text-muted-foreground tabular-nums">
                                        {course.progress}%
                                    </span>
                                </div>
                                <p className="text-xs text-muted-foreground">
                                    {course.status === 'completed' && course.completed_at
                                        ? `Completed ${formatDate(course.completed_at)}`
                                        : course.last_accessed_at
                                          ? `Last studied ${formatDate(course.last_accessed_at)}`
                                          : 'Not started yet'}
                                </p>
                                <div className="mt-auto flex flex-wrap gap-2 pt-1">
                                    <LinkButton href={`/learn/${course.slug}`} size="sm">
                                        {course.status === 'completed'
                                            ? 'Review'
                                            : course.progress > 0
                                              ? 'Resume'
                                              : 'Start'}
                                    </LinkButton>
                                    {course.certificate_number ? (
                                        <LinkButton
                                            href={`/learn/${course.slug}/certificate`}
                                            size="sm"
                                            variant="outline"
                                        >
                                            <Award className="h-3.5 w-3.5" aria-hidden="true" /> Certificate
                                        </LinkButton>
                                    ) : null}
                                </div>
                            </div>
                        </li>
                    ))}
                </ul>
            )}
        </AppLayout>
    );
}
