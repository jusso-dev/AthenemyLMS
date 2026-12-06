import { Link } from '@inertiajs/react';
import { ArrowDown, ArrowUp, BarChart3 } from 'lucide-react';

import { Pagination, type Paginator } from '@/components/analytics/pagination';
import { TimelineChart, type TimelinePoint } from '@/components/analytics/timeline-chart';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { EmptyState, PageHeader, Progress, Stat, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { cn, formatMoney } from '@/lib/utils';

interface Totals {
    learners: number;
    active_7d: number;
    active_30d: number;
    enrollments: number;
    completions: number;
    completion_rate: number;
    avg_progress: number;
}

interface CourseMetric {
    id: number;
    title: string;
    slug: string;
    status: string;
    learners: number;
    active_30d: number;
    completions: number;
    completion_rate: number;
    avg_progress: number;
}

interface Props {
    totals: Totals;
    revenue: { currency: string; net_cents: number }[];
    timeline: TimelinePoint[];
    courses: Paginator<CourseMetric>;
    sort: string;
    direction: 'asc' | 'desc';
    period: 'day' | 'week' | 'month';
}

const columns: { key: string; label: string; numeric?: boolean }[] = [
    { key: 'title', label: 'Course' },
    { key: 'learners', label: 'Learners', numeric: true },
    { key: 'active_30d', label: 'Active (30d)', numeric: true },
    { key: 'completions', label: 'Completions', numeric: true },
    { key: 'completion_rate', label: 'Completion rate', numeric: true },
    { key: 'avg_progress', label: 'Avg. progress', numeric: true },
];

export default function Overview({ totals, revenue, timeline, courses, sort, direction, period }: Props) {
    const query = (changes: Record<string, string>) => {
        const params = new URLSearchParams({ sort, direction, period, ...changes });
        return `/dashboard/analytics?${params.toString()}`;
    };

    return (
        <AppLayout title="Analytics">
            <PageHeader
                eyebrow="Teach"
                title="Analytics"
                description="Engagement, completion, and revenue across the courses you manage."
            />

            <div className="mb-6 grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                <Stat
                    label="Learners"
                    value={totals.learners}
                    hint={`${totals.enrollments} active or completed enrolments`}
                />
                <Stat
                    label="Active learners"
                    value={totals.active_7d}
                    hint={`${totals.active_30d} in the last 30 days`}
                />
                <Stat
                    label="Completion rate"
                    value={`${Math.round(totals.completion_rate)}%`}
                    hint={`${totals.completions} completed · avg. progress ${Math.round(totals.avg_progress)}%`}
                />
                <Stat
                    label="Net revenue"
                    value={
                        revenue.length === 0 ? (
                            formatMoney(0)
                        ) : (
                            <span className="flex flex-col">
                                {revenue.map((row) => (
                                    <span key={row.currency}>{formatMoney(row.net_cents, row.currency)}</span>
                                ))}
                            </span>
                        )
                    }
                    hint="Payments minus refunds"
                />
            </div>

            <Card className="mb-6">
                <CardHeader className="flex-row flex-wrap items-center justify-between gap-2">
                    <CardTitle>Enrolments over time</CardTitle>
                    <div role="group" aria-label="Group by" className="flex gap-1">
                        {(['day', 'week', 'month'] as const).map((unit) => (
                            <Link
                                key={unit}
                                href={query({ period: unit })}
                                preserveScroll
                                aria-current={period === unit ? 'true' : undefined}
                                className={cn(
                                    'rounded-md border px-3 py-1 text-xs capitalize',
                                    period === unit
                                        ? 'border-primary bg-primary text-primary-foreground'
                                        : 'hover:bg-muted',
                                )}
                            >
                                {unit}
                            </Link>
                        ))}
                    </div>
                </CardHeader>
                <CardContent>
                    <TimelineChart points={timeline} unit={period} />
                </CardContent>
            </Card>

            <h2 className="mb-3 font-serif text-lg font-semibold">Courses</h2>
            {courses.data.length === 0 ? (
                <EmptyState
                    icon={<BarChart3 className="h-8 w-8" />}
                    title="No courses yet"
                    description="Course metrics appear here once you manage a course."
                />
            ) : (
                <>
                    <Table>
                        <thead>
                            <tr>
                                {columns.map((column) => {
                                    const active = sort === column.key;
                                    const next = active && direction === 'desc' ? 'asc' : 'desc';
                                    return (
                                        <Th
                                            key={column.key}
                                            className={column.numeric ? 'text-right' : undefined}
                                            aria-sort={
                                                active ? (direction === 'asc' ? 'ascending' : 'descending') : 'none'
                                            }
                                        >
                                            <Link
                                                href={query({ sort: column.key, direction: next, page: '1' })}
                                                preserveScroll
                                                className="inline-flex items-center gap-1 hover:text-foreground"
                                            >
                                                {column.label}
                                                {active ? (
                                                    direction === 'asc' ? (
                                                        <ArrowUp className="h-3 w-3" aria-hidden="true" />
                                                    ) : (
                                                        <ArrowDown className="h-3 w-3" aria-hidden="true" />
                                                    )
                                                ) : null}
                                            </Link>
                                        </Th>
                                    );
                                })}
                                <Th>
                                    <span className="sr-only">Actions</span>
                                </Th>
                            </tr>
                        </thead>
                        <tbody>
                            {courses.data.map((course) => (
                                <tr key={course.id}>
                                    <Td>
                                        <div className="font-medium">{course.title}</div>
                                        <Badge
                                            variant={course.status === 'published' ? 'success' : 'secondary'}
                                            className="mt-1 capitalize"
                                        >
                                            {course.status}
                                        </Badge>
                                    </Td>
                                    <Td className="text-right tabular-nums">{course.learners}</Td>
                                    <Td className="text-right tabular-nums">{course.active_30d}</Td>
                                    <Td className="text-right tabular-nums">{course.completions}</Td>
                                    <Td className="text-right tabular-nums">{Math.round(course.completion_rate)}%</Td>
                                    <Td className="w-40">
                                        <div className="flex items-center gap-2">
                                            <Progress
                                                value={course.avg_progress}
                                                label={`${course.title} average progress`}
                                            />
                                            <span className="w-10 text-right text-xs tabular-nums">
                                                {Math.round(course.avg_progress)}%
                                            </span>
                                        </div>
                                    </Td>
                                    <Td className="text-right">
                                        <Link
                                            href={`/dashboard/courses/${course.slug}/reports`}
                                            className="text-sm text-primary hover:underline"
                                        >
                                            Report<span className="sr-only"> for {course.title}</span>
                                        </Link>
                                    </Td>
                                </tr>
                            ))}
                        </tbody>
                    </Table>
                    <Pagination links={courses.links} label="Course pages" />
                </>
            )}
        </AppLayout>
    );
}
