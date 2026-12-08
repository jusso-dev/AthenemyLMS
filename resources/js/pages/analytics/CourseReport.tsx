import { Link } from '@inertiajs/react';
import { AlertTriangle, Check, Download, Minus } from 'lucide-react';

import { Pagination, type Paginator } from '@/components/analytics/pagination';
import { CourseManageTabs, type CourseRef } from '@/components/social/course-tabs';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { EmptyState, PageHeader, Progress, Stat, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDate, formatMoney } from '@/lib/utils';

type Risk = 'on_track' | 'inactive' | 'overdue';

interface Learner {
    user_id: number;
    name: string;
    email: string;
    status: string;
    enrolled_at: string;
    due_at: string | null;
    completed_at: string | null;
    lessons_done: number;
    lessons_total: number;
    progress: number;
    last_active_at: string | null;
    assessment_avg: number | null;
    risk: Risk;
    completed_lessons: number[];
}

interface AtRisk {
    user_id: number;
    name: string;
    email: string;
    progress: number;
    last_active_at: string | null;
    due_at: string | null;
    risk: Risk;
}

interface Props {
    course: CourseRef;
    totals: { learners: number; active_7d: number; completions: number; completion_rate: number; avg_progress: number };
    revenue: { currency: string; net_cents: number }[];
    lessons: { id: number; title: string }[];
    learners: Paginator<Learner>;
    at_risk: AtRisk[];
    at_risk_total: number;
    risk_only: boolean;
}

const riskLabel: Record<Risk, string> = { on_track: 'On track', inactive: 'Inactive 14+ days', overdue: 'Overdue' };

function RiskBadge({ risk }: { risk: Risk }) {
    const variant = risk === 'on_track' ? 'success' : risk === 'overdue' ? 'destructive' : 'warning';
    return <Badge variant={variant}>{riskLabel[risk]}</Badge>;
}

export default function CourseReport({
    course,
    totals,
    revenue,
    lessons,
    learners,
    at_risk,
    at_risk_total,
    risk_only,
}: Props) {
    const reportUrl = `/dashboard/courses/${course.slug}/reports`;

    return (
        <AppLayout title={`${course.title} · Reports`}>
            <PageHeader
                eyebrow="Course report"
                title={course.title}
                description="Learner progress, activity completion, and learners who need attention."
                actions={
                    <a
                        href={`/dashboard/courses/${course.slug}/reports/export`}
                        className="inline-flex h-10 items-center gap-2 rounded-md border bg-card px-4 text-sm font-medium hover:bg-muted"
                    >
                        <Download className="h-4 w-4" aria-hidden="true" /> Export CSV
                    </a>
                }
            />
            <CourseManageTabs course={course} />

            <div className="mb-6 grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                <Stat label="Learners" value={totals.learners} hint={`${totals.active_7d} active this week`} />
                <Stat
                    label="Completion rate"
                    value={`${Math.round(totals.completion_rate)}%`}
                    hint={`${totals.completions} completed`}
                />
                <Stat label="Average progress" value={`${Math.round(totals.avg_progress)}%`} />
                <Stat
                    label="Net revenue"
                    value={
                        revenue.length
                            ? revenue.map((row) => formatMoney(row.net_cents, row.currency)).join(' · ')
                            : formatMoney(0)
                    }
                />
            </div>

            <Card className="mb-6">
                <CardHeader>
                    <CardTitle className="flex items-center gap-2">
                        <AlertTriangle className="h-5 w-5 text-warning" aria-hidden="true" /> At-risk learners
                    </CardTitle>
                    <CardDescription>
                        Inactive for more than 14 days or past their due date without completing.
                        {at_risk_total > at_risk.length ? ` Showing ${at_risk.length} of ${at_risk_total}.` : ''}
                    </CardDescription>
                    {at_risk_total > 0 ? (
                        <Link
                            href={`${reportUrl}?risk=1`}
                            preserveScroll
                            className="text-sm font-medium text-primary hover:underline"
                        >
                            View all {at_risk_total} at-risk learners
                        </Link>
                    ) : null}
                </CardHeader>
                <CardContent>
                    {at_risk.length === 0 ? (
                        <p className="text-sm text-muted-foreground">Nobody is at risk right now.</p>
                    ) : (
                        <ul className="divide-y">
                            {at_risk.map((learner) => (
                                <li
                                    key={learner.user_id}
                                    className="flex flex-wrap items-center justify-between gap-2 py-2"
                                >
                                    <div>
                                        <div className="font-medium">{learner.name}</div>
                                        <div className="text-xs text-muted-foreground">
                                            {learner.email} · last active {formatDate(learner.last_active_at)}
                                            {learner.due_at ? ` · due ${formatDate(learner.due_at)}` : ''}
                                        </div>
                                    </div>
                                    <div className="flex items-center gap-3">
                                        <span className="text-sm tabular-nums">{learner.progress}%</span>
                                        <RiskBadge risk={learner.risk} />
                                    </div>
                                </li>
                            ))}
                        </ul>
                    )}
                </CardContent>
            </Card>

            <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
                <h2 className="font-serif text-lg font-semibold">
                    {risk_only ? 'At-risk learners' : 'Learner progress'}
                </h2>
                {risk_only ? (
                    <Link href={reportUrl} preserveScroll className="text-sm text-primary hover:underline">
                        Show all learners
                    </Link>
                ) : null}
            </div>
            {learners.data.length === 0 ? (
                <EmptyState title="No learners yet" description="Progress appears once learners enrol." />
            ) : (
                <>
                    <Table>
                        <thead>
                            <tr>
                                <Th>Learner</Th>
                                <Th>Status</Th>
                                <Th>Lessons</Th>
                                <Th className="text-right">Assessment avg.</Th>
                                <Th>Last access</Th>
                                <Th>Risk</Th>
                            </tr>
                        </thead>
                        <tbody>
                            {learners.data.map((learner) => (
                                <tr key={learner.user_id}>
                                    <Td>
                                        <div className="font-medium">{learner.name}</div>
                                        <div className="text-xs text-muted-foreground">{learner.email}</div>
                                    </Td>
                                    <Td className="capitalize">{learner.status}</Td>
                                    <Td className="w-48">
                                        <div className="flex items-center gap-2">
                                            <Progress
                                                value={learner.progress}
                                                label={`${learner.name} lesson completion`}
                                            />
                                            <span className="w-16 text-right text-xs tabular-nums">
                                                {learner.lessons_done}/{learner.lessons_total}
                                            </span>
                                        </div>
                                    </Td>
                                    <Td className="text-right tabular-nums">
                                        {learner.assessment_avg === null
                                            ? '—'
                                            : `${learner.assessment_avg.toFixed(1)}%`}
                                    </Td>
                                    <Td>{formatDate(learner.last_active_at)}</Td>
                                    <Td>
                                        <RiskBadge risk={learner.risk} />
                                    </Td>
                                </tr>
                            ))}
                        </tbody>
                    </Table>

                    <h2 className="mt-8 mb-3 font-serif text-lg font-semibold">Activity completion</h2>
                    {lessons.length === 0 ? (
                        <p className="text-sm text-muted-foreground">This course has no visible lessons.</p>
                    ) : (
                        <Table>
                            <caption className="sr-only">Lesson completion by learner</caption>
                            <thead>
                                <tr>
                                    <Th scope="col" className="sticky left-0 z-10">
                                        Learner
                                    </Th>
                                    {lessons.map((lesson, index) => (
                                        <Th key={lesson.id} scope="col" className="text-center" title={lesson.title}>
                                            <span aria-hidden="true">{index + 1}</span>
                                            <span className="sr-only">{lesson.title}</span>
                                        </Th>
                                    ))}
                                </tr>
                            </thead>
                            <tbody>
                                {learners.data.map((learner) => (
                                    <tr key={learner.user_id}>
                                        <Th scope="row" className="sticky left-0 bg-card font-normal">
                                            {learner.name}
                                        </Th>
                                        {lessons.map((lesson) => {
                                            const done = learner.completed_lessons.includes(lesson.id);
                                            return (
                                                <Td key={lesson.id} className="text-center">
                                                    {done ? (
                                                        <Check
                                                            className="mx-auto h-4 w-4 text-success"
                                                            aria-label="Completed"
                                                        />
                                                    ) : (
                                                        <Minus
                                                            className="mx-auto h-4 w-4 text-muted-foreground"
                                                            aria-label="Not completed"
                                                        />
                                                    )}
                                                </Td>
                                            );
                                        })}
                                    </tr>
                                ))}
                            </tbody>
                        </Table>
                    )}
                    <Pagination links={learners.links} label="Learner pages" />
                </>
            )}
        </AppLayout>
    );
}
