import { Form, router, useForm } from '@inertiajs/react';
import { ArrowLeft, Check, Download, Paperclip, Trash2, Users } from 'lucide-react';
import type { FormEvent } from 'react';

import { PdfAnnotator } from '@/components/assessments/pdf-annotator';
import {
    manageUrl,
    optionList,
    statusLabels,
    workflowLabels,
    type Answer,
    type AssessmentType,
    type CourseRef,
    type ModerationMethod,
    type QuestionOptions,
    type QuestionType,
    type RubricCriterion,
    type SubmissionFile,
    type SubmissionStatus,
    type WorkflowState,
} from '@/components/assessments/types';
import { Badge } from '@/components/ui/badge';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input, InputError, Select, Textarea } from '@/components/ui/form';
import { PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface ReviewItem {
    id: number;
    type: QuestionType;
    prompt: string;
    options: QuestionOptions;
    correct_answers: Array<number | string | null>;
    points: number;
    answer: Answer | null;
    earned: number | null;
}

interface Marker {
    id: number;
    name: string | null;
    score: number | null;
    scale_value: number | null;
    feedback: string | null;
    marked: boolean;
}

interface Props {
    course: CourseRef;
    assessment: {
        id: number;
        title: string;
        type: AssessmentType;
        passing_score: number;
        marking_workflow: boolean;
        moderation_method: ModerationMethod;
        blind: boolean;
        team_submission: boolean;
        late_penalty_per_day: number;
    };
    learner: { id: number | null; name: string; email: string | null; blind: boolean };
    submission: {
        id: number;
        attempt_number: number;
        status: SubmissionStatus;
        workflow_state: WorkflowState;
        score: number;
        raw_score: number | null;
        scale_value: number | null;
        graded: boolean;
        feedback: string | null;
        response_text: string | null;
        has_file: boolean;
        rubric_scores: Record<string, number> | null;
        late_minutes: number;
        late_penalty: number;
        team: boolean;
        team_override: boolean;
        released_at: string | null;
        submitted_at: string;
    };
    files: SubmissionFile[];
    feedback_files: SubmissionFile[];
    scale: string[] | null;
    states: { value: WorkflowState; label: string }[];
    markers: Marker[];
    my_mark: { score: number | null; scale_value: number | null; feedback: string | null; marked: boolean } | null;
    can_release: boolean;
    review: ReviewItem[];
    rubric: RubricCriterion[];
}

function lateLabel(minutes: number) {
    if (minutes < 60) return `${minutes} min late`;
    if (minutes < 60 * 24) return `${Math.round(minutes / 60)} h late`;
    return `${Math.round(minutes / 1440)} days late`;
}

function filled(scores: Record<string, number | ''>) {
    return Object.fromEntries(Object.entries(scores).filter(([, value]) => value !== ''));
}

export default function Grade({
    course,
    assessment,
    learner,
    submission,
    files,
    feedback_files,
    scale,
    states,
    markers,
    my_mark,
    can_release,
    review,
    rubric,
}: Props) {
    const manual = review.filter((item) => item.type === 'long_answer');
    const usesQuestions = manual.length > 0;
    const usesRubric = !usesQuestions && rubric.length > 0;
    const usesScale = !usesQuestions && !usesRubric && scale !== null;
    const workflow = assessment.marking_workflow;

    const form = useForm({
        score: !submission.graded ? '' : String(submission.raw_score ?? submission.score),
        scale_value: submission.scale_value === null ? '' : String(submission.scale_value),
        workflow_state: (workflow
            ? submission.graded
                ? submission.workflow_state
                : 'ready_for_review'
            : null) as WorkflowState | null,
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
            scale_value: usesScale && data.scale_value !== '' ? Number(data.scale_value) : null,
            score: usesQuestions || usesRubric || usesScale ? null : data.score === '' ? null : Number(data.score),
            rubric_scores: usesRubric ? filled(data.rubric_scores) : {},
            question_scores: usesQuestions ? filled(data.question_scores) : {},
        }));
        form.put(manageUrl(course, `/grading/${submission.id}`));
    }

    return (
        <AppLayout title={`Grade ${learner.name}`} wide>
            <LinkButton variant="ghost" href={manageUrl(course, '/grading')} className="mb-4">
                <ArrowLeft className="h-4 w-4" /> Grading queue
            </LinkButton>
            <PageHeader
                eyebrow={`${assessment.title} · attempt ${submission.attempt_number}`}
                title={learner.name}
                description={[
                    learner.blind ? 'Blind marking: identities are hidden' : learner.email,
                    `submitted ${formatDateTime(submission.submitted_at)}`,
                    submission.late_minutes > 0 ? lateLabel(submission.late_minutes) : null,
                ]
                    .filter(Boolean)
                    .join(' · ')}
                actions={
                    <div className="flex flex-wrap gap-2">
                        {submission.team ? (
                            <Badge variant="outline">
                                <Users className="mr-1 h-3.5 w-3.5" /> Team submission
                            </Badge>
                        ) : null}
                        <Badge variant={submission.status === 'submitted' ? 'warning' : 'secondary'}>
                            {workflow ? workflowLabels[submission.workflow_state] : statusLabels[submission.status]}
                        </Badge>
                    </div>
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
                                {submission.has_file && files.length === 0 ? (
                                    <a
                                        className="text-primary hover:underline"
                                        href={manageUrl(course, `/submissions/${submission.id}/file`)}
                                    >
                                        Download attached file
                                    </a>
                                ) : null}
                                {files.length ? (
                                    <ul className="grid gap-1">
                                        {files.map((file) => (
                                            <li key={file.id} className="flex flex-wrap items-center gap-3">
                                                <a
                                                    className="text-primary hover:underline"
                                                    href={manageUrl(course, `/assessment-files/${file.id}`)}
                                                >
                                                    <Paperclip className="mr-1 inline h-4 w-4" />
                                                    {file.name}
                                                </a>
                                                {file.is_pdf ? (
                                                    <a
                                                        className="text-xs text-muted-foreground hover:underline"
                                                        href={manageUrl(
                                                            course,
                                                            `/assessment-files/${file.id}/annotated`,
                                                        )}
                                                    >
                                                        <Download className="mr-1 inline h-3.5 w-3.5" />
                                                        Download annotated PDF
                                                    </a>
                                                ) : null}
                                            </li>
                                        ))}
                                    </ul>
                                ) : null}
                            </CardContent>
                        </Card>
                    ) : null}

                    {files
                        .filter((file) => file.is_pdf)
                        .map((file) => (
                            <Card key={file.id}>
                                <CardHeader>
                                    <CardTitle>Annotate {file.name}</CardTitle>
                                </CardHeader>
                                <CardContent>
                                    <PdfAnnotator
                                        fileUrl={manageUrl(course, `/assessment-files/${file.id}`)}
                                        saveUrl={manageUrl(course, `/assessment-files/${file.id}/annotations`)}
                                        initial={file.annotations}
                                        editable
                                    />
                                </CardContent>
                            </Card>
                        ))}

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
                            {usesScale ? (
                                <Field label="Grade" htmlFor="scale_value" error={errors.scale_value}>
                                    <Select
                                        id="scale_value"
                                        value={form.data.scale_value}
                                        onChange={(e) => form.setData('scale_value', e.target.value)}
                                    >
                                        <option value="">Choose…</option>
                                        {scale!.map((label, i) => (
                                            <option key={i} value={i}>
                                                {label}
                                            </option>
                                        ))}
                                    </Select>
                                </Field>
                            ) : null}
                            {!usesRubric && !usesQuestions && !usesScale ? (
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
                            {submission.late_penalty > 0 ? (
                                <p className="text-xs text-muted-foreground">
                                    A late penalty of {submission.late_penalty} points comes off the mark.
                                </p>
                            ) : null}
                            {workflow ? (
                                <Field label="Workflow state" htmlFor="workflow_state" error={errors.workflow_state}>
                                    <Select
                                        id="workflow_state"
                                        value={form.data.workflow_state ?? 'ready_for_review'}
                                        onChange={(e) =>
                                            form.setData('workflow_state', e.target.value as WorkflowState)
                                        }
                                    >
                                        {states
                                            .filter((state) => state.value !== 'not_marked')
                                            .filter((state) => can_release || state.value !== 'released')
                                            .map((state) => (
                                                <option key={state.value} value={state.value}>
                                                    {state.label}
                                                </option>
                                            ))}
                                    </Select>
                                </Field>
                            ) : (
                                <Checkbox
                                    label="Return to the learner now"
                                    checked={form.data.returned}
                                    onChange={(e) => form.setData('returned', e.target.checked)}
                                />
                            )}
                            {submission.team ? (
                                <p className="text-xs text-muted-foreground">
                                    {submission.team_override
                                        ? 'This learner has an individual grade that overrides the team grade.'
                                        : 'Grading here gives this learner an individual grade instead of the team grade.'}
                                </p>
                            ) : null}
                            <InputError message={errors.question_scores ?? errors.rubric_scores} />
                            <Button type="submit" disabled={form.processing}>
                                {form.processing ? 'Saving…' : 'Save grade'}
                            </Button>
                        </CardContent>
                    </Card>
                    {markers.length ? (
                        <MarkersCard
                            course={course}
                            submissionId={submission.id}
                            markers={markers}
                            myMark={my_mark}
                            scale={scale}
                            method={assessment.moderation_method}
                        />
                    ) : null}
                    <FeedbackFilesCard course={course} submissionId={submission.id} files={feedback_files} />
                </aside>
            </form>
        </AppLayout>
    );
}

function MarkersCard({
    course,
    submissionId,
    markers,
    myMark,
    scale,
    method,
}: {
    course: CourseRef;
    submissionId: number;
    markers: Marker[];
    myMark: Props['my_mark'];
    scale: string[] | null;
    method: ModerationMethod;
}) {
    const methodText = {
        moderator: 'You set the agreed mark above.',
        average: 'The agreed mark is the average once everyone has marked.',
        highest: 'The agreed mark is the highest once everyone has marked.',
    }[method];

    return (
        <Card>
            <CardHeader>
                <CardTitle>Markers</CardTitle>
                <p className="text-xs text-muted-foreground">{methodText}</p>
            </CardHeader>
            <CardContent className="grid gap-3 text-sm">
                <ul className="grid gap-1">
                    {markers.map((marker) => (
                        <li key={marker.id} className="flex justify-between gap-2">
                            <span>{marker.name}</span>
                            <span className="tabular-nums text-muted-foreground">
                                {marker.marked
                                    ? scale && marker.scale_value !== null
                                        ? scale[marker.scale_value]
                                        : `${marker.score ?? '—'}%`
                                    : 'Not marked yet'}
                            </span>
                        </li>
                    ))}
                </ul>
                {myMark ? (
                    <Form
                        action={manageUrl(course, `/grading/${submissionId}/mark`)}
                        method="put"
                        options={{ preserveScroll: true }}
                        className="grid gap-2 border-t pt-3"
                        aria-label="Your mark"
                    >
                        {({ errors, processing }) => (
                            <>
                                {scale ? (
                                    <Field label="Your mark" htmlFor="my-scale">
                                        <Select
                                            id="my-scale"
                                            name="scale_value"
                                            defaultValue={myMark.scale_value ?? ''}
                                        >
                                            <option value="">Choose…</option>
                                            {scale.map((label, i) => (
                                                <option key={i} value={i}>
                                                    {label}
                                                </option>
                                            ))}
                                        </Select>
                                    </Field>
                                ) : (
                                    <Field label="Your mark (%)" htmlFor="my-score">
                                        <Input
                                            id="my-score"
                                            name="score"
                                            type="number"
                                            min={0}
                                            max={100}
                                            defaultValue={myMark.score ?? ''}
                                        />
                                    </Field>
                                )}
                                <Field label="Your notes" htmlFor="my-feedback">
                                    <Textarea id="my-feedback" name="feedback" defaultValue={myMark.feedback ?? ''} />
                                </Field>
                                <InputError message={errors.score ?? errors.scale_value} />
                                <Button type="submit" variant="outline" disabled={processing}>
                                    Save my mark
                                </Button>
                            </>
                        )}
                    </Form>
                ) : null}
            </CardContent>
        </Card>
    );
}

function FeedbackFilesCard({
    course,
    submissionId,
    files,
}: {
    course: CourseRef;
    submissionId: number;
    files: SubmissionFile[];
}) {
    return (
        <Card>
            <CardHeader>
                <CardTitle>Feedback files</CardTitle>
                <p className="text-xs text-muted-foreground">
                    Attach marked-up documents or an audio or video comment.
                </p>
            </CardHeader>
            <CardContent className="grid gap-3 text-sm">
                {files.length ? (
                    <ul className="grid gap-2">
                        {files.map((file) => (
                            <li key={file.id} className="grid gap-1">
                                <div className="flex items-center justify-between gap-2">
                                    <a
                                        className="text-primary hover:underline"
                                        href={manageUrl(course, `/assessment-files/${file.id}`)}
                                    >
                                        {file.name}
                                    </a>
                                    <Button
                                        variant="ghost"
                                        size="icon"
                                        aria-label={`Remove ${file.name}`}
                                        onClick={() =>
                                            router.delete(manageUrl(course, `/assessment-files/${file.id}`), {
                                                preserveScroll: true,
                                            })
                                        }
                                    >
                                        <Trash2 className="h-4 w-4" />
                                    </Button>
                                </div>
                                {file.media === 'audio' ? (
                                    <audio
                                        controls
                                        src={manageUrl(course, `/assessment-files/${file.id}`)}
                                        className="w-full"
                                    />
                                ) : null}
                                {file.media === 'video' ? (
                                    <video
                                        controls
                                        src={manageUrl(course, `/assessment-files/${file.id}`)}
                                        className="w-full rounded"
                                    />
                                ) : null}
                            </li>
                        ))}
                    </ul>
                ) : null}
                <Form
                    action={manageUrl(course, `/grading/${submissionId}/feedback-files`)}
                    method="post"
                    options={{ preserveScroll: true }}
                    resetOnSuccess
                    className="grid gap-2"
                >
                    {({ errors, processing }) => (
                        <>
                            <input
                                type="file"
                                name="files[]"
                                multiple
                                aria-label="Feedback files"
                                accept=".pdf,.doc,.docx,.txt,.zip,.png,.jpg,.mp3,.m4a,.wav,.ogg,.mp4,.webm,.mov"
                                className="max-w-full min-w-0 text-sm file:mr-3 file:rounded-md file:border file:border-input file:bg-card file:px-3 file:py-1.5 file:text-sm"
                            />
                            <InputError message={errors.files ?? errors['files.0']} />
                            <Button type="submit" variant="outline" disabled={processing}>
                                Attach
                            </Button>
                        </>
                    )}
                </Form>
            </CardContent>
        </Card>
    );
}

function AnswerView({ item }: { item: ReviewItem }) {
    const chosen = new Set(
        (Array.isArray(item.answer) ? item.answer : item.answer === null ? [] : [item.answer]).map(String),
    );
    const correct = new Set(item.correct_answers.map(String));
    const options = optionList(item.options);

    if (!Array.isArray(item.options)) {
        return <StructuredAnswer item={item} />;
    }

    if (!options.length) {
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
            {options.map((option, i) => (
                <li key={i} className="flex items-center gap-2">
                    {correct.has(String(i)) ? (
                        <Check className="h-4 w-4 text-success" aria-label="Correct" />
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

/** Learner answer vs. key for matching, ordering, numerical, cloze, drag-into-text and essays. */
function StructuredAnswer({ item }: { item: ReviewItem }) {
    const options = Array.isArray(item.options) ? {} : item.options;
    const given = Array.isArray(item.answer) ? item.answer : [];
    const key = item.correct_answers;

    if (item.type === 'long_answer' || item.type === 'numerical') {
        return (
            <div className="grid gap-1">
                <div className="rounded-md bg-muted px-3 py-2 text-sm whitespace-pre-wrap">
                    {typeof item.answer === 'string' && item.answer ? (
                        item.answer
                    ) : (
                        <span className="text-muted-foreground">No answer</span>
                    )}
                </div>
            </div>
        );
    }
    const labels =
        item.type === 'matching'
            ? (options.stems ?? [])
            : item.type === 'ordering'
              ? (options.items ?? []).map((_, i) => `Position ${i + 1}`)
              : key.map((_, i) => `Gap ${i + 1}`);
    const choiceText = (value: unknown, gap: number) => {
        if (value === null || value === undefined || value === '') return '—';
        if (item.type === 'matching' || item.type === 'drag_drop_text') return options.choices?.[Number(value)] ?? '—';
        if (item.type === 'ordering') return options.items?.[Number(value)] ?? '—';
        const part = options.parts?.[gap];
        if (part?.type === 'multi_choice') return part.choices?.[Number(value)] ?? '—';
        return typeof value === 'string' || typeof value === 'number' ? String(value) : '—';
    };

    return (
        <ul className="grid gap-1 text-sm">
            {labels.map((label, i) => {
                const expected = key[i];
                const right =
                    String(given[i] ?? '') !== '' && String(given[i]).toLowerCase() === String(expected).toLowerCase();
                return (
                    <li key={i} className="flex flex-wrap items-center gap-2">
                        {right ? (
                            <Check className="h-4 w-4 text-success" aria-label="Correct" />
                        ) : (
                            <span className="h-4 w-4" />
                        )}
                        <span className="text-muted-foreground">{label}:</span>
                        <span className="font-medium">{choiceText(given[i], i)}</span>
                        {!right && expected !== undefined ? (
                            <span className="text-xs text-muted-foreground">(key: {choiceText(expected, i)})</span>
                        ) : null}
                    </li>
                );
            })}
        </ul>
    );
}
