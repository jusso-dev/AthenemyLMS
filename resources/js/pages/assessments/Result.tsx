import { Link } from '@inertiajs/react';
import { ArrowLeft, Check, Lock, X } from 'lucide-react';

import {
    learnUrl,
    statusLabels,
    type Answer,
    type AssessmentType,
    type CourseRef,
    type FeedbackMode,
    type QuestionType,
} from '@/components/assessments/types';
import { Badge } from '@/components/ui/badge';
import { LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { cn, formatDateTime } from '@/lib/utils';

import type { HistoryRow } from './Intro';

interface ReviewItem {
    id: number;
    type: QuestionType;
    prompt: string;
    options: string[];
    points: number;
    answer: Answer | null;
    earned?: number | null;
    correct_answers?: Array<number | string>;
    explanation?: string | null;
}

interface Props {
    course: CourseRef;
    assessment: {
        id: number;
        title: string;
        type: AssessmentType;
        passing_score: number;
        feedback_mode: FeedbackMode;
        closes_at: string | null;
    };
    submission: {
        summary: HistoryRow;
        response_text: string | null;
        has_file: boolean;
        feedback: string | null;
        graded_at: string | null;
    };
    answers_visible: boolean;
    review: ReviewItem[];
    rubric: { id: number; title: string; points: number; awarded: number | null }[];
}

function withheldMessage(mode: FeedbackMode, closesAt: string | null, status: string) {
    if (status === 'submitted') return 'Your teacher is grading this submission.';
    if (mode === 'after_close')
        return `Results are released after the assessment closes${closesAt ? ` on ${formatDateTime(closesAt)}` : ''}.`;
    if (mode === 'after_passing') return 'Detailed results are shown once you pass.';
    return 'Your teacher has chosen not to show results for this assessment.';
}

export default function Result({ course, assessment, submission, answers_visible, review, rubric }: Props) {
    const { summary } = submission;

    return (
        <AppLayout title={`${assessment.title} — result`}>
            <Link
                href={learnUrl(course, assessment.id)}
                className="mb-4 inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
            >
                <ArrowLeft className="h-4 w-4" /> Back to {assessment.title}
            </Link>
            <PageHeader
                eyebrow={`Attempt ${summary.attempt_number} · ${statusLabels[summary.status]}`}
                title={assessment.title}
            />

            <div className="grid max-w-3xl gap-6">
                <Card>
                    <CardContent className="flex flex-col gap-4 pt-6 sm:flex-row sm:items-center sm:justify-between">
                        {summary.result_visible && summary.score !== null ? (
                            <div className="flex items-center gap-4">
                                <div className="text-4xl font-semibold tabular-nums">{summary.score}%</div>
                                <div className="grid gap-1">
                                    <Badge variant={summary.passed ? 'success' : 'destructive'}>
                                        {summary.passed ? 'Passed' : 'Not passed'}
                                    </Badge>
                                    <span className="text-xs text-muted-foreground">
                                        Pass mark {assessment.passing_score}%
                                    </span>
                                </div>
                            </div>
                        ) : (
                            <p className="flex items-center gap-2 text-sm text-muted-foreground">
                                <Lock className="h-4 w-4" aria-hidden="true" />
                                {withheldMessage(assessment.feedback_mode, assessment.closes_at, summary.status)}
                            </p>
                        )}
                        <LinkButton variant="outline" href={learnUrl(course, assessment.id)}>
                            Attempts overview
                        </LinkButton>
                    </CardContent>
                </Card>

                {submission.feedback ? (
                    <Card>
                        <CardHeader>
                            <CardTitle>Teacher feedback</CardTitle>
                        </CardHeader>
                        <CardContent className="text-sm whitespace-pre-wrap">{submission.feedback}</CardContent>
                    </Card>
                ) : null}

                {rubric.length ? (
                    <Card>
                        <CardHeader>
                            <CardTitle>Rubric</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-2">
                            {rubric.map((criterion) => (
                                <div key={criterion.id} className="flex items-center justify-between text-sm">
                                    <span>{criterion.title}</span>
                                    <span className="tabular-nums">
                                        {criterion.awarded ?? '—'} / {criterion.points}
                                    </span>
                                </div>
                            ))}
                        </CardContent>
                    </Card>
                ) : null}

                {submission.response_text || submission.has_file ? (
                    <Card>
                        <CardHeader>
                            <CardTitle>Your submission</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-3 text-sm">
                            {submission.response_text ? (
                                <p className="whitespace-pre-wrap">{submission.response_text}</p>
                            ) : null}
                            {submission.has_file ? (
                                <a
                                    className="text-primary hover:underline"
                                    href={`/dashboard/courses/${course.slug}/submissions/${summary.id}/file`}
                                >
                                    Download your file
                                </a>
                            ) : null}
                        </CardContent>
                    </Card>
                ) : null}

                {review.length ? (
                    <section aria-labelledby="review-heading" className="grid gap-3">
                        <h2 id="review-heading" className="text-lg font-semibold">
                            Your answers
                        </h2>
                        {review.map((item, index) => (
                            <ReviewCard key={item.id} item={item} index={index} answersVisible={answers_visible} />
                        ))}
                    </section>
                ) : null}
            </div>
        </AppLayout>
    );
}

function ReviewCard({ item, index, answersVisible }: { item: ReviewItem; index: number; answersVisible: boolean }) {
    const chosen = new Set(
        (Array.isArray(item.answer) ? item.answer : item.answer === null ? [] : [item.answer]).map(String),
    );
    const correct = new Set((item.correct_answers ?? []).map(String));

    return (
        <Card>
            <CardContent className="grid gap-3 pt-6">
                <div className="flex items-start justify-between gap-3">
                    <p className="text-sm whitespace-pre-wrap">
                        <span className="mr-1 font-semibold">{index + 1}.</span>
                        {item.prompt}
                    </p>
                    {item.earned !== undefined ? (
                        <Badge variant="outline" className="shrink-0 tabular-nums">
                            {item.earned ?? '—'} / {item.points}
                        </Badge>
                    ) : null}
                </div>
                {item.options.length ? (
                    <ul className="grid gap-1">
                        {item.options.map((option, i) => {
                            const isChosen = chosen.has(String(i));
                            const isCorrect = answersVisible && correct.has(String(i));
                            return (
                                <li
                                    key={i}
                                    className={cn(
                                        'flex items-center gap-2 rounded-md border px-3 py-1.5 text-sm',
                                        isCorrect && 'border-emerald-400 bg-emerald-50 dark:bg-emerald-950',
                                        isChosen &&
                                            answersVisible &&
                                            !isCorrect &&
                                            'border-red-300 bg-red-50 dark:bg-red-950',
                                    )}
                                >
                                    {isCorrect ? (
                                        <Check className="h-4 w-4 text-emerald-600" aria-label="Correct answer" />
                                    ) : null}
                                    {isChosen && answersVisible && !isCorrect ? (
                                        <X className="h-4 w-4 text-red-600" aria-label="Incorrect" />
                                    ) : null}
                                    <span>{option}</span>
                                    {isChosen ? (
                                        <span className="ml-auto text-xs text-muted-foreground">Your answer</span>
                                    ) : null}
                                </li>
                            );
                        })}
                    </ul>
                ) : (
                    <div className="rounded-md bg-muted px-3 py-2 text-sm whitespace-pre-wrap">
                        {typeof item.answer === 'string' && item.answer ? (
                            item.answer
                        ) : (
                            <span className="text-muted-foreground">No answer</span>
                        )}
                    </div>
                )}
                {answersVisible && item.type === 'short_answer' && item.correct_answers?.length ? (
                    <p className="text-xs text-muted-foreground">Accepted: {item.correct_answers.join(' · ')}</p>
                ) : null}
                {answersVisible && item.explanation ? (
                    <p className="text-sm text-muted-foreground">{item.explanation}</p>
                ) : null}
            </CardContent>
        </Card>
    );
}
