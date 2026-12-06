import { useForm } from '@inertiajs/react';
import { ArrowLeft, Check } from 'lucide-react';
import type { FormEvent } from 'react';

import {
    manageUrl,
    statusLabels,
    type Answer,
    type AssessmentType,
    type CourseRef,
    type QuestionType,
    type RubricCriterion,
    type SubmissionStatus,
} from '@/components/assessments/types';
import { Badge } from '@/components/ui/badge';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input, InputError, Textarea } from '@/components/ui/form';
import { PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface ReviewItem {
    id: number;
    type: QuestionType;
    prompt: string;
    options: string[];
    correct_answers: Array<number | string>;
    points: number;
    answer: Answer | null;
    earned: number | null;
}

interface Props {
    course: CourseRef;
    assessment: { id: number; title: string; type: AssessmentType; passing_score: number };
    learner: { id: number; name: string; email: string };
    submission: {
        id: number;
        attempt_number: number;
        status: SubmissionStatus;
        score: number;
        feedback: string | null;
        response_text: string | null;
        has_file: boolean;
        rubric_scores: Record<string, number> | null;
        submitted_at: string;
    };
    review: ReviewItem[];
    rubric: RubricCriterion[];
}

function filled(scores: Record<string, number | ''>) {
    return Object.fromEntries(Object.entries(scores).filter(([, value]) => value !== ''));
}

export default function Grade({ course, assessment, learner, submission, review, rubric }: Props) {
    const manual = review.filter((item) => item.type === 'long_answer');
    const usesQuestions = manual.length > 0;
    const usesRubric = !usesQuestions && rubric.length > 0;

    const form = useForm({
        score: submission.status === 'submitted' ? '' : String(submission.score),
        rubric_scores: Object.fromEntries(rubric.map((c) => [c.id, submission.rubric_scores?.[c.id] ?? ''])) as Record<
            string,
            number | ''
        >,
        question_scores: Object.fromEntries(manual.map((q) => [q.id, q.earned ?? ''])) as Record<string, number | ''>,
        feedback: submission.feedback ?? '',
        returned: submission.status === 'returned',
    });
    const errors = form.errors as Record<string, string | undefined>;

    function submit(event: FormEvent) {
        event.preventDefault();
        form.transform((data) => ({
            ...data,
            score: usesQuestions || usesRubric ? null : data.score === '' ? null : Number(data.score),
            rubric_scores: usesRubric ? filled(data.rubric_scores) : {},
            question_scores: usesQuestions ? filled(data.question_scores) : {},
        }));
        form.put(manageUrl(course, `/grading/${submission.id}`));
    }

    return (
        <AppLayout title={`Grade ${learner.name}`}>
            <LinkButton variant="ghost" href={manageUrl(course, '/grading')} className="mb-4">
                <ArrowLeft className="h-4 w-4" /> Grading queue
            </LinkButton>
            <PageHeader
                eyebrow={`${assessment.title} · attempt ${submission.attempt_number}`}
                title={learner.name}
                description={`${learner.email} · submitted ${formatDateTime(submission.submitted_at)}`}
                actions={
                    <Badge variant={submission.status === 'submitted' ? 'warning' : 'secondary'}>
                        {statusLabels[submission.status]}
                    </Badge>
                }
            />

            <form onSubmit={submit} className="grid gap-6 lg:grid-cols-[1fr_22rem]">
                <div className="grid content-start gap-4">
                    {submission.response_text || submission.has_file ? (
                        <Card>
                            <CardHeader>
                                <CardTitle>Submission</CardTitle>
                            </CardHeader>
                            <CardContent className="grid gap-3 text-sm">
                                {submission.response_text ? (
                                    <p className="whitespace-pre-wrap">{submission.response_text}</p>
                                ) : null}
                                {submission.has_file ? (
                                    <a
                                        className="text-primary hover:underline"
                                        href={manageUrl(course, `/submissions/${submission.id}/file`)}
                                    >
                                        Download attached file
                                    </a>
                                ) : null}
                            </CardContent>
                        </Card>
                    ) : null}

                    {review.map((item, index) => (
                        <Card key={item.id}>
                            <CardContent className="grid gap-3 pt-6">
                                <div className="flex items-start justify-between gap-3">
                                    <p className="text-sm whitespace-pre-wrap">
                                        <span className="mr-1 font-semibold">{index + 1}.</span>
                                        {item.prompt}
                                    </p>
                                    {item.type !== 'long_answer' ? (
                                        <Badge variant="outline" className="shrink-0 tabular-nums">
                                            {item.earned ?? 0} / {item.points}
                                        </Badge>
                                    ) : null}
                                </div>
                                <AnswerView item={item} />
                                {item.type === 'long_answer' ? (
                                    <Field
                                        label={`Points (out of ${item.points})`}
                                        htmlFor={`q-${item.id}`}
                                        error={errors[`question_scores.${item.id}`]}
                                    >
                                        <Input
                                            id={`q-${item.id}`}
                                            type="number"
                                            min={0}
                                            max={item.points}
                                            className="w-32"
                                            value={form.data.question_scores[item.id] ?? ''}
                                            onChange={(e) =>
                                                form.setData('question_scores', {
                                                    ...form.data.question_scores,
                                                    [item.id]: e.target.value === '' ? '' : Number(e.target.value),
                                                })
                                            }
                                        />
                                    </Field>
                                ) : null}
                            </CardContent>
                        </Card>
                    ))}
                </div>

                <aside className="grid content-start gap-4 lg:sticky lg:top-4">
                    <Card>
                        <CardHeader>
                            <CardTitle>Grade</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-4">
                            {usesRubric ? (
                                <fieldset className="grid gap-3">
                                    <legend className="mb-1 text-sm font-medium">Rubric</legend>
                                    {rubric.map((criterion) => (
                                        <Field
                                            key={criterion.id}
                                            label={`${criterion.title} (out of ${criterion.points})`}
                                            htmlFor={`r-${criterion.id}`}
                                            error={errors[`rubric_scores.${criterion.id}`]}
                                            hint={criterion.description ?? undefined}
                                        >
                                            <Input
                                                id={`r-${criterion.id}`}
                                                type="number"
                                                min={0}
                                                max={criterion.points}
                                                value={form.data.rubric_scores[criterion.id] ?? ''}
                                                onChange={(e) =>
                                                    form.setData('rubric_scores', {
                                                        ...form.data.rubric_scores,
                                                        [criterion.id]:
                                                            e.target.value === '' ? '' : Number(e.target.value),
                                                    })
                                                }
                                            />
                                        </Field>
                                    ))}
                                </fieldset>
                            ) : null}
                            {!usesRubric && !usesQuestions ? (
                                <Field
                                    label="Score (%)"
                                    htmlFor="score"
                                    error={errors.score}
                                    hint={`Pass mark ${assessment.passing_score}%`}
                                >
                                    <Input
                                        id="score"
                                        type="number"
                                        min={0}
                                        max={100}
                                        value={form.data.score}
                                        onChange={(e) => form.setData('score', e.target.value)}
                                    />
                                </Field>
                            ) : null}
                            {usesQuestions ? (
                                <p className="text-xs text-muted-foreground">
                                    The score combines auto-graded questions with the points you award for written
                                    answers.
                                </p>
                            ) : null}
                            <Field label="Feedback" htmlFor="feedback" error={errors.feedback}>
                                <Textarea
                                    id="feedback"
                                    value={form.data.feedback}
                                    onChange={(e) => form.setData('feedback', e.target.value)}
                                    className="min-h-32"
                                />
                            </Field>
                            <Checkbox
                                label="Return to the learner now"
                                checked={form.data.returned}
                                onChange={(e) => form.setData('returned', e.target.checked)}
                            />
                            <InputError message={errors.question_scores ?? errors.rubric_scores} />
                            <Button type="submit" disabled={form.processing}>
                                {form.processing ? 'Saving…' : 'Save grade'}
                            </Button>
                        </CardContent>
                    </Card>
                </aside>
            </form>
        </AppLayout>
    );
}

function AnswerView({ item }: { item: ReviewItem }) {
    const chosen = new Set(
        (Array.isArray(item.answer) ? item.answer : item.answer === null ? [] : [item.answer]).map(String),
    );
    const correct = new Set(item.correct_answers.map(String));

    if (!item.options.length) {
        return (
            <div className="grid gap-1">
                <div className="rounded-md bg-muted px-3 py-2 text-sm whitespace-pre-wrap">
                    {typeof item.answer === 'string' && item.answer ? (
                        item.answer
                    ) : (
                        <span className="text-muted-foreground">No answer</span>
                    )}
                </div>
                {item.type === 'short_answer' ? (
                    <p className="text-xs text-muted-foreground">Accepts: {item.correct_answers.join(' · ')}</p>
                ) : null}
            </div>
        );
    }

    return (
        <ul className="grid gap-1 text-sm">
            {item.options.map((option, i) => (
                <li key={i} className="flex items-center gap-2">
                    {correct.has(String(i)) ? (
                        <Check className="h-4 w-4 text-emerald-600" aria-label="Correct" />
                    ) : (
                        <span className="h-4 w-4" />
                    )}
                    <span
                        className={
                            chosen.has(String(i))
                                ? 'font-medium underline decoration-gold decoration-2'
                                : 'text-muted-foreground'
                        }
                    >
                        {option}
                    </span>
                    {chosen.has(String(i)) ? <span className="text-xs text-muted-foreground">(chosen)</span> : null}
                </li>
            ))}
        </ul>
    );
}
