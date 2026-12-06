import { Form, Link } from '@inertiajs/react';
import { ArrowLeft, CalendarClock, ListChecks, Repeat, Timer } from 'lucide-react';
import type { ReactNode } from 'react';

import {
    assessmentTypeLabels,
    gradingMethodLabels,
    learnUrl,
    statusLabels,
    type AssessmentType,
    type CourseRef,
    type FeedbackMode,
    type GradingMethod,
    type SubmissionStatus,
} from '@/components/assessments/types';
import { Badge } from '@/components/ui/badge';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface Props {
    course: CourseRef;
    assessment: {
        id: number;
        title: string;
        description: string | null;
        type: AssessmentType;
        passing_score: number;
        max_attempts: number | null;
        time_limit_minutes: number | null;
        opens_at: string | null;
        closes_at: string | null;
        feedback_mode: FeedbackMode;
        grading_method: GradingMethod;
    };
    attempts_used: number;
    open_attempt: { id: number; attempt_number: number; deadline_at: string | null } | null;
    blocked: string | null;
    history: HistoryRow[];
    preview: boolean;
}

export interface HistoryRow {
    id: number;
    attempt_number: number;
    status: SubmissionStatus;
    submitted_at: string;
    result_visible: boolean;
    score: number | null;
    passed: boolean | null;
}

export default function Intro({ course, assessment, attempts_used, open_attempt, blocked, history, preview }: Props) {
    const remaining = assessment.max_attempts ? Math.max(0, assessment.max_attempts - attempts_used) : null;

    return (
        <AppLayout title={assessment.title}>
            <Link
                href={`/learn/${course.slug}`}
                className="mb-4 inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
            >
                <ArrowLeft className="h-4 w-4" /> Back to {course.title}
            </Link>
            <PageHeader eyebrow={assessmentTypeLabels[assessment.type]} title={assessment.title} />
            {preview ? <PreviewNotice /> : null}

            <div className="grid max-w-3xl gap-6">
                {assessment.description ? (
                    <Card>
                        <CardContent className="pt-6 text-sm whitespace-pre-wrap">{assessment.description}</CardContent>
                    </Card>
                ) : null}

                <dl className="grid gap-3 sm:grid-cols-2">
                    <Fact icon={<Repeat className="h-4 w-4" />} label="Attempts">
                        {attempts_used} used
                        {remaining !== null ? ` · ${remaining} remaining` : ' · unlimited'}
                    </Fact>
                    <Fact icon={<Timer className="h-4 w-4" />} label="Time limit">
                        {assessment.time_limit_minutes ? `${assessment.time_limit_minutes} minutes` : 'Untimed'}
                    </Fact>
                    <Fact icon={<CalendarClock className="h-4 w-4" />} label="Window">
                        {assessment.opens_at || assessment.closes_at
                            ? `${formatDateTime(assessment.opens_at)} → ${formatDateTime(assessment.closes_at)}`
                            : 'Always open'}
                    </Fact>
                    <Fact icon={<ListChecks className="h-4 w-4" />} label="Grading">
                        Pass at {assessment.passing_score}% ·{' '}
                        {gradingMethodLabels[assessment.grading_method].toLowerCase()} counts
                    </Fact>
                </dl>

                <Card>
                    <CardContent className="flex flex-col gap-3 pt-6 sm:flex-row sm:items-center sm:justify-between">
                        {open_attempt ? (
                            <>
                                <p className="text-sm">
                                    Attempt {open_attempt.attempt_number} is in progress
                                    {open_attempt.deadline_at
                                        ? ` — due by ${formatDateTime(open_attempt.deadline_at)}`
                                        : ''}
                                    .
                                </p>
                                <LinkButton
                                    variant="gold"
                                    href={learnUrl(course, assessment.id, `/attempts/${open_attempt.id}`)}
                                >
                                    {preview ? 'Resume preview' : 'Resume attempt'}
                                </LinkButton>
                            </>
                        ) : blocked ? (
                            <p role="status" className="text-sm text-muted-foreground">
                                {blocked}
                            </p>
                        ) : (
                            <>
                                <p className="text-sm text-muted-foreground">
                                    {assessment.time_limit_minutes
                                        ? 'The timer starts as soon as you begin and keeps running if you leave the page.'
                                        : 'Your answers save as you go.'}
                                </p>
                                <Form action={learnUrl(course, assessment.id, '/attempts')} method="post">
                                    {({ processing }) => (
                                        <Button type="submit" variant="gold" disabled={processing}>
                                            {preview
                                                ? 'Start preview'
                                                : attempts_used > 0
                                                  ? 'Start new attempt'
                                                  : 'Start'}
                                        </Button>
                                    )}
                                </Form>
                            </>
                        )}
                    </CardContent>
                </Card>

                {history.length ? (
                    <section aria-labelledby="history-heading" className="grid gap-3">
                        <h2 id="history-heading" className="text-lg font-semibold">
                            Your attempts
                        </h2>
                        <HistoryTable course={course} assessmentId={assessment.id} history={history} />
                    </section>
                ) : null}
            </div>
        </AppLayout>
    );
}

function Fact({ icon, label, children }: { icon: ReactNode; label: string; children: ReactNode }) {
    return (
        <div className="rounded-lg border bg-card p-4">
            <dt className="flex items-center gap-2 text-xs font-medium tracking-wide text-muted-foreground uppercase">
                {icon}
                {label}
            </dt>
            <dd className="mt-1 text-sm">{children}</dd>
        </div>
    );
}

export function HistoryTable({
    course,
    assessmentId,
    history,
}: {
    course: CourseRef;
    assessmentId: number;
    history: HistoryRow[];
}) {
    return (
        <Table>
            <thead>
                <tr>
                    <Th>Attempt</Th>
                    <Th>Submitted</Th>
                    <Th>Status</Th>
                    <Th className="text-right">Result</Th>
                </tr>
            </thead>
            <tbody>
                {history.map((row) => (
                    <tr key={row.id}>
                        <Td>
                            <Link
                                href={learnUrl(course, assessmentId, `/results/${row.id}`)}
                                className="text-primary hover:underline"
                            >
                                #{row.attempt_number}
                            </Link>
                        </Td>
                        <Td>{formatDateTime(row.submitted_at)}</Td>
                        <Td>{statusLabels[row.status]}</Td>
                        <Td className="text-right">
                            {row.result_visible && row.score !== null ? (
                                <span className="inline-flex items-center gap-2">
                                    <span className="tabular-nums">{row.score}%</span>
                                    <Badge variant={row.passed ? 'success' : 'destructive'}>
                                        {row.passed ? 'Passed' : 'Not passed'}
                                    </Badge>
                                </span>
                            ) : (
                                <span className="text-muted-foreground">
                                    {row.status === 'submitted' ? 'Pending' : 'Not released'}
                                </span>
                            )}
                        </Td>
                    </tr>
                ))}
            </tbody>
        </Table>
    );
}

export function PreviewNotice() {
    return (
        <p
            role="note"
            className="mb-6 max-w-3xl rounded-md border border-amber-300 bg-amber-50 px-4 py-3 text-sm text-amber-900 dark:border-amber-800 dark:bg-amber-950 dark:text-amber-100"
        >
            Preview mode: you're viewing this as staff. Preview attempts are graded for you but never count towards
            attempts, the gradebook, or course completion.
        </p>
    );
}
