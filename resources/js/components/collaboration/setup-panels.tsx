import { Form, router } from '@inertiajs/react';
import { Download, Upload } from 'lucide-react';
import { useState } from 'react';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input, InputError, Select, Textarea } from '@/components/ui/form';
import { Table, Td, Th } from '@/components/ui/misc';

interface WorkshopReview {
    id: number;
    reviewer: string | null;
    reviewer_id: number;
    grade: number | null;
    grading_grade: number | null;
    grading_grade_override: number | null;
    assessed: boolean;
}

interface WorkshopSubmissionRow {
    id: number;
    title: string;
    author: string | null;
    author_id: number;
    grade: number | null;
    grade_override: number | null;
    feedback: string | null;
    assessments: WorkshopReview[];
}

export interface Details {
    criteria?: {
        id: number;
        description: string;
        max_score: number;
        weight: number;
        levels: { score: number; definition: string }[];
    }[];
    phases?: { key: string; label: string }[];
    submissions?: WorkshopSubmissionRow[];
    examples?: { id: number; title: string }[];
    learners?: { id: number; name: string }[];
    without_submission?: number;
    categories?: { id: number; name: string }[];
    pending?: number;
    entries?: number;
    options?: { id: number; text: string; max_answers: number | null }[];
    questions?: { id: number; kind: string; label: string; options: string[]; required: boolean }[];
    kinds?: string[];
    responses?: number;
    fields?: {
        id: number;
        name: string;
        kind: string;
        required: boolean;
        options: string[];
        description: string | null;
    }[];
    ready?: boolean;
    main_library?: string | null;
    package_title?: string | null;
    file_count?: number;
}

export interface SetupProps {
    course: { id: number; title: string; slug: string };
    activity: {
        id: number;
        kind: string;
        kind_label: string | null;
        title: string;
        intro: string | null;
        opens_at: string | null;
        closes_at: string | null;
        settings: Record<string, unknown>;
        learner_url: string;
        module_id: number | null;
        settings_url: string | null;
    };
    details: Details;
}

const base = (props: SetupProps) => `/dashboard/courses/${props.course.slug}/collaboration/${props.activity.id}`;
const pct = (value: number | null) => (value === null ? '—' : `${Math.round(value * 10) / 10}%`);

function remove(url: string, what: string) {
    if (window.confirm(`Remove ${what}?`)) router.delete(url, { preserveScroll: true });
}

export function WorkshopSetup(props: SetupProps) {
    const { details, activity } = props;
    const phase = typeof activity.settings.phase === 'string' ? activity.settings.phase : 'setup';
    const strategy = typeof activity.settings.strategy === 'string' ? activity.settings.strategy : 'accumulative';
    const [levels, setLevels] = useState('0: Missing\n1: Developing\n2: Secure\n3: Excellent');

    return (
        <>
            <Card>
                <CardHeader>
                    <CardTitle className="text-base">Phase</CardTitle>
                </CardHeader>
                <CardContent>
                    <Form
                        action={`${base(props)}/phase`}
                        method="put"
                        className="grid gap-3"
                        options={{ preserveScroll: true }}
                    >
                        {({ errors, processing }) => (
                            <>
                                <div role="radiogroup" aria-label="Workshop phase" className="flex flex-wrap gap-2">
                                    {(details.phases ?? []).map((item) => (
                                        <label
                                            key={item.key}
                                            className="flex cursor-pointer items-center gap-2 rounded-full border px-3 py-1 text-sm has-[:checked]:border-gold has-[:checked]:bg-accent"
                                        >
                                            <input
                                                type="radio"
                                                name="phase"
                                                value={item.key}
                                                defaultChecked={item.key === phase}
                                            />
                                            {item.label}
                                        </label>
                                    ))}
                                </div>
                                <InputError message={errors.phase} />
                                <div>
                                    <Button type="submit" size="sm" disabled={processing}>
                                        Switch phase
                                    </Button>
                                </div>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>

            <Card>
                <CardHeader>
                    <CardTitle className="text-base">Assessment form</CardTitle>
                </CardHeader>
                <CardContent className="grid gap-4">
                    {(details.criteria ?? []).length === 0 ? (
                        <p className="text-sm text-muted-foreground">No criteria yet.</p>
                    ) : (
                        <ol className="grid gap-2">
                            {(details.criteria ?? []).map((criterion) => (
                                <li
                                    key={criterion.id}
                                    className="flex items-start justify-between gap-2 rounded-md border p-3 text-sm"
                                >
                                    <div>
                                        <div className="font-medium">{criterion.description}</div>
                                        <div className="text-xs text-muted-foreground">
                                            {strategy === 'rubric'
                                                ? criterion.levels
                                                      .map((level) => `${level.score}: ${level.definition}`)
                                                      .join(' · ')
                                                : `Out of ${criterion.max_score} · weight ${criterion.weight}`}
                                        </div>
                                    </div>
                                    <Button
                                        size="sm"
                                        variant="ghost"
                                        onClick={() =>
                                            remove(`${base(props)}/criteria/${criterion.id}`, 'this criterion')
                                        }
                                    >
                                        Remove<span className="sr-only"> {criterion.description}</span>
                                    </Button>
                                </li>
                            ))}
                        </ol>
                    )}
                    <Form
                        action={`${base(props)}/criteria`}
                        method="post"
                        className="grid gap-3"
                        resetOnSuccess
                        options={{ preserveScroll: true }}
                        transform={(data) => ({
                            ...data,
                            levels: JSON.stringify(
                                levels
                                    .split('\n')
                                    .map((line) => line.trim())
                                    .filter(Boolean)
                                    .map((line) => {
                                        const [score, ...rest] = line.split(':');
                                        return { score: Number(score) || 0, definition: rest.join(':').trim() || line };
                                    }),
                            ),
                        })}
                    >
                        {({ errors, processing }) => (
                            <>
                                <Field label="Criterion" htmlFor="criterion" error={errors.description}>
                                    <Input id="criterion" name="description" required />
                                </Field>
                                <div className="grid gap-3 sm:grid-cols-2">
                                    <Field label="Maximum score" htmlFor="max_score" error={errors.max_score}>
                                        <Input
                                            id="max_score"
                                            name="max_score"
                                            type="number"
                                            min={1}
                                            max={100}
                                            defaultValue={10}
                                        />
                                    </Field>
                                    <Field label="Weight" htmlFor="weight" error={errors.weight}>
                                        <Input
                                            id="weight"
                                            name="weight"
                                            type="number"
                                            min={0}
                                            max={100}
                                            defaultValue={1}
                                        />
                                    </Field>
                                </div>
                                {strategy === 'rubric' ? (
                                    <Field
                                        label="Rubric levels"
                                        htmlFor="levels"
                                        hint="One per line as score: description."
                                        error={errors.levels}
                                    >
                                        <Textarea
                                            id="levels"
                                            rows={4}
                                            value={levels}
                                            onChange={(event) => setLevels(event.target.value)}
                                        />
                                    </Field>
                                ) : null}
                                <div>
                                    <Button type="submit" size="sm" disabled={processing}>
                                        Add criterion
                                    </Button>
                                </div>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>

            <Card>
                <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2">
                    <CardTitle className="text-base">Submissions and allocation</CardTitle>
                    <div className="flex flex-wrap gap-2">
                        <Button
                            size="sm"
                            variant="outline"
                            onClick={() =>
                                router.post(
                                    `${base(props)}/allocations`,
                                    { method: 'random' },
                                    { preserveScroll: true },
                                )
                            }
                        >
                            Allocate reviewers
                        </Button>
                        <Button
                            size="sm"
                            variant="outline"
                            onClick={() => router.post(`${base(props)}/grades`, {}, { preserveScroll: true })}
                        >
                            Recalculate grades
                        </Button>
                    </div>
                </CardHeader>
                <CardContent className="grid gap-4">
                    <p className="text-xs text-muted-foreground">
                        {details.submissions?.length ?? 0} submissions · {details.without_submission ?? 0} learners
                        haven’t submitted.
                    </p>
                    {(details.submissions ?? []).map((submission) => (
                        <details key={submission.id} className="rounded-md border p-3 text-sm">
                            <summary className="flex cursor-pointer flex-wrap items-center justify-between gap-2">
                                <span>
                                    <span className="font-medium">{submission.title}</span>{' '}
                                    <span className="text-muted-foreground">by {submission.author}</span>
                                </span>
                                <span className="tabular-nums">
                                    {pct(submission.grade_override ?? submission.grade)}
                                    {submission.grade_override !== null ? ' (override)' : ''}
                                </span>
                            </summary>
                            <div className="mt-3 grid gap-3">
                                <Table aria-label={`Reviews of ${submission.title}`}>
                                    <thead>
                                        <tr>
                                            <Th>Reviewer</Th>
                                            <Th>Grade given</Th>
                                            <Th>Assessment grade</Th>
                                            <Th>
                                                <span className="sr-only">Actions</span>
                                            </Th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {submission.assessments.map((review) => (
                                            <tr key={review.id}>
                                                <Td>
                                                    {review.reviewer}
                                                    {!review.assessed ? (
                                                        <Badge variant="warning" className="ml-1">
                                                            Not yet
                                                        </Badge>
                                                    ) : null}
                                                </Td>
                                                <Td>{pct(review.grade)}</Td>
                                                <Td>
                                                    <Form
                                                        action={`${base(props)}/overrides`}
                                                        method="post"
                                                        className="flex items-center gap-1"
                                                        options={{ preserveScroll: true }}
                                                    >
                                                        <input type="hidden" name="assessment_id" value={review.id} />
                                                        <label className="sr-only" htmlFor={`gg-${review.id}`}>
                                                            Assessment grade override for {review.reviewer}
                                                        </label>
                                                        <Input
                                                            id={`gg-${review.id}`}
                                                            name="grade"
                                                            type="number"
                                                            min={0}
                                                            max={100}
                                                            step="0.1"
                                                            className="h-8 w-20"
                                                            placeholder={
                                                                review.grading_grade === null
                                                                    ? '—'
                                                                    : String(Math.round(review.grading_grade))
                                                            }
                                                            defaultValue={review.grading_grade_override ?? ''}
                                                        />
                                                        <Button type="submit" size="sm" variant="ghost">
                                                            Set
                                                        </Button>
                                                    </Form>
                                                </Td>
                                                <Td>
                                                    {!review.assessed ? (
                                                        <Button
                                                            size="sm"
                                                            variant="ghost"
                                                            onClick={() =>
                                                                router.post(
                                                                    `${base(props)}/allocations`,
                                                                    { method: 'remove', assessment_id: review.id },
                                                                    { preserveScroll: true },
                                                                )
                                                            }
                                                        >
                                                            Unallocate
                                                        </Button>
                                                    ) : null}
                                                </Td>
                                            </tr>
                                        ))}
                                    </tbody>
                                </Table>
                                <Form
                                    action={`${base(props)}/allocations`}
                                    method="post"
                                    className="flex flex-wrap items-end gap-2"
                                    options={{ preserveScroll: true }}
                                >
                                    {({ errors }) => (
                                        <>
                                            <input type="hidden" name="method" value="manual" />
                                            <input type="hidden" name="submission_id" value={submission.id} />
                                            <Field
                                                label="Add reviewer"
                                                htmlFor={`reviewer-${submission.id}`}
                                                error={errors.reviewer_id}
                                            >
                                                <Select id={`reviewer-${submission.id}`} name="reviewer_id">
                                                    {(details.learners ?? []).map((learner) => (
                                                        <option key={learner.id} value={learner.id}>
                                                            {learner.name}
                                                        </option>
                                                    ))}
                                                </Select>
                                            </Field>
                                            <Button type="submit" size="sm" variant="outline">
                                                Allocate
                                            </Button>
                                        </>
                                    )}
                                </Form>
                                <Form
                                    action={`${base(props)}/overrides`}
                                    method="post"
                                    className="grid gap-2"
                                    options={{ preserveScroll: true }}
                                >
                                    {({ errors }) => (
                                        <>
                                            <input type="hidden" name="submission_id" value={submission.id} />
                                            <div className="grid gap-2 sm:grid-cols-[140px_1fr]">
                                                <Field
                                                    label="Override grade (%)"
                                                    htmlFor={`override-${submission.id}`}
                                                    error={errors.grade}
                                                >
                                                    <Input
                                                        id={`override-${submission.id}`}
                                                        name="grade"
                                                        type="number"
                                                        min={0}
                                                        max={100}
                                                        step="0.1"
                                                        defaultValue={submission.grade_override ?? ''}
                                                    />
                                                </Field>
                                                <Field label="Feedback to the author" htmlFor={`fb-${submission.id}`}>
                                                    <Input
                                                        id={`fb-${submission.id}`}
                                                        name="feedback"
                                                        defaultValue={submission.feedback ?? ''}
                                                    />
                                                </Field>
                                            </div>
                                            <div>
                                                <Button type="submit" size="sm" variant="outline">
                                                    Save override
                                                </Button>
                                            </div>
                                        </>
                                    )}
                                </Form>
                            </div>
                        </details>
                    ))}
                </CardContent>
            </Card>

            <Card>
                <CardHeader>
                    <CardTitle className="text-base">Example submissions</CardTitle>
                </CardHeader>
                <CardContent className="grid gap-3">
                    {(details.examples ?? []).map((example) => (
                        <p key={example.id} className="text-sm">
                            {example.title}
                        </p>
                    ))}
                    <Form
                        action={`${base(props)}/examples`}
                        method="post"
                        className="grid gap-2"
                        resetOnSuccess
                        options={{ preserveScroll: true }}
                    >
                        {({ errors, processing }) => (
                            <>
                                <Field label="Example title" htmlFor="example-title" error={errors.title}>
                                    <Input id="example-title" name="title" required />
                                </Field>
                                <Field label="Example text (Markdown)" htmlFor="example-body" error={errors.body}>
                                    <Textarea id="example-body" name="body" rows={4} required />
                                </Field>
                                <div>
                                    <Button type="submit" size="sm" variant="outline" disabled={processing}>
                                        Add example
                                    </Button>
                                </div>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>
        </>
    );
}

export function GlossarySetup(props: SetupProps) {
    const { details, activity } = props;
    return (
        <>
            <Card>
                <CardHeader>
                    <CardTitle className="text-base">Entries</CardTitle>
                </CardHeader>
                <CardContent className="grid gap-3 text-sm">
                    <p>
                        {details.entries ?? 0} approved · {details.pending ?? 0} waiting for approval.{' '}
                        <a href={activity.learner_url} className="text-primary underline-offset-4 hover:underline">
                            Review entries
                        </a>
                    </p>
                    <div className="flex flex-wrap gap-2">
                        <a
                            href={`${base(props)}/glossary-export`}
                            className="inline-flex h-8 items-center gap-1 rounded-md border px-3 text-xs hover:bg-muted"
                        >
                            <Download className="h-3 w-3" aria-hidden="true" /> Export (Moodle XML)
                        </a>
                    </div>
                    <Form
                        action={`${base(props)}/glossary-import`}
                        method="post"
                        className="flex flex-wrap items-end gap-2"
                        resetOnSuccess
                    >
                        {({ errors, processing }) => (
                            <>
                                <Field label="Import Moodle glossary XML" htmlFor="glossary-file" error={errors.file}>
                                    <Input
                                        id="glossary-file"
                                        name="file"
                                        type="file"
                                        accept=".xml,application/xml,text/xml"
                                        required
                                    />
                                </Field>
                                <Button type="submit" size="sm" variant="outline" disabled={processing}>
                                    <Upload className="h-4 w-4" aria-hidden="true" /> Import
                                </Button>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>
            <Card>
                <CardHeader>
                    <CardTitle className="text-base">Categories</CardTitle>
                </CardHeader>
                <CardContent className="grid gap-3">
                    <div className="flex flex-wrap gap-1">
                        {(details.categories ?? []).map((category) => (
                            <Badge key={category.id} variant="outline">
                                {category.name}
                            </Badge>
                        ))}
                    </div>
                    <Form
                        action={`${base(props)}/categories`}
                        method="post"
                        className="flex items-end gap-2"
                        resetOnSuccess
                        options={{ preserveScroll: true }}
                    >
                        {({ errors, processing }) => (
                            <>
                                <Field label="New category" htmlFor="category-name" error={errors.name}>
                                    <Input id="category-name" name="name" required />
                                </Field>
                                <Button type="submit" size="sm" disabled={processing}>
                                    Add
                                </Button>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>
        </>
    );
}

export function ChoiceSetup(props: SetupProps) {
    const { details } = props;
    return (
        <Card>
            <CardHeader>
                <CardTitle className="text-base">Options</CardTitle>
            </CardHeader>
            <CardContent className="grid gap-3">
                <ol className="grid gap-2">
                    {(details.options ?? []).map((option) => (
                        <li
                            key={option.id}
                            className="flex items-center justify-between gap-2 rounded-md border p-2 text-sm"
                        >
                            <span>
                                {option.text}
                                {option.max_answers ? (
                                    <span className="text-xs text-muted-foreground"> · limit {option.max_answers}</span>
                                ) : null}
                            </span>
                            <Button
                                size="sm"
                                variant="ghost"
                                onClick={() => remove(`${base(props)}/options/${option.id}`, 'this option')}
                            >
                                Remove<span className="sr-only"> {option.text}</span>
                            </Button>
                        </li>
                    ))}
                </ol>
                <Form
                    action={`${base(props)}/options`}
                    method="post"
                    className="grid gap-2 sm:grid-cols-[1fr_120px_auto] sm:items-end"
                    resetOnSuccess
                    options={{ preserveScroll: true }}
                >
                    {({ errors, processing }) => (
                        <>
                            <Field label="Option" htmlFor="option-text" error={errors.text}>
                                <Input id="option-text" name="text" required />
                            </Field>
                            <Field label="Limit" htmlFor="option-limit" error={errors.max_answers}>
                                <Input id="option-limit" name="max_answers" type="number" min={1} />
                            </Field>
                            <Button type="submit" size="sm" disabled={processing}>
                                Add option
                            </Button>
                        </>
                    )}
                </Form>
            </CardContent>
        </Card>
    );
}

const QUESTION_LABELS: Record<string, string> = {
    multiple_choice: 'Multiple choice (one answer)',
    multiple_answer: 'Multiple choice (several answers)',
    rating: 'Rating scale',
    short_text: 'Short text',
    long_text: 'Long text',
    numeric: 'Number',
    info: 'Information (no answer)',
};

export function FeedbackSetup(props: SetupProps) {
    const { details, activity } = props;
    const [kind, setKind] = useState('multiple_choice');
    return (
        <Card>
            <CardHeader>
                <CardTitle className="text-base">Questions</CardTitle>
                <p className="text-xs text-muted-foreground">
                    {details.responses ?? 0} responses ·{' '}
                    <a href={activity.learner_url} className="text-primary underline-offset-4 hover:underline">
                        See results
                    </a>
                </p>
            </CardHeader>
            <CardContent className="grid gap-4">
                <ol className="grid gap-2">
                    {(details.questions ?? []).map((question) => (
                        <li
                            key={question.id}
                            className="flex items-start justify-between gap-2 rounded-md border p-3 text-sm"
                        >
                            <div>
                                <div className="font-medium">{question.label}</div>
                                <div className="text-xs text-muted-foreground">
                                    {QUESTION_LABELS[question.kind] ?? question.kind}
                                    {question.required ? ' · required' : ''}
                                    {question.options.length > 0 && question.kind !== 'rating'
                                        ? ` · ${question.options.join(', ')}`
                                        : ''}
                                </div>
                            </div>
                            <Button
                                size="sm"
                                variant="ghost"
                                onClick={() => remove(`${base(props)}/questions/${question.id}`, 'this question')}
                            >
                                Remove<span className="sr-only"> {question.label}</span>
                            </Button>
                        </li>
                    ))}
                </ol>
                <Form
                    action={`${base(props)}/questions`}
                    method="post"
                    className="grid gap-3"
                    resetOnSuccess
                    options={{ preserveScroll: true }}
                >
                    {({ errors, processing }) => (
                        <>
                            <Field label="Question type" htmlFor="question-kind" error={errors.kind}>
                                <Select
                                    id="question-kind"
                                    name="kind"
                                    value={kind}
                                    onChange={(event) => setKind(event.target.value)}
                                >
                                    {(details.kinds ?? []).map((item) => (
                                        <option key={item} value={item}>
                                            {QUESTION_LABELS[item] ?? item}
                                        </option>
                                    ))}
                                </Select>
                            </Field>
                            <Field
                                label={kind === 'info' ? 'Text (Markdown)' : 'Question'}
                                htmlFor="question-label"
                                error={errors.label}
                            >
                                <Textarea id="question-label" name="label" rows={2} required />
                            </Field>
                            {kind === 'multiple_choice' || kind === 'multiple_answer' ? (
                                <Field label="Options (one per line)" htmlFor="question-options" error={errors.options}>
                                    <Textarea id="question-options" name="options" rows={3} />
                                </Field>
                            ) : kind === 'rating' ? (
                                <Field label="Top of scale" htmlFor="question-scale" error={errors.options}>
                                    <Input
                                        id="question-scale"
                                        name="options"
                                        type="number"
                                        min={2}
                                        max={10}
                                        defaultValue={5}
                                    />
                                </Field>
                            ) : null}
                            {kind !== 'info' ? <Checkbox name="required" value="1" label="Required" /> : null}
                            <div>
                                <Button type="submit" size="sm" disabled={processing}>
                                    Add question
                                </Button>
                            </div>
                        </>
                    )}
                </Form>
            </CardContent>
        </Card>
    );
}

export function DatabaseSetup(props: SetupProps) {
    const { details } = props;
    const [kind, setKind] = useState('text');
    return (
        <>
            <Card>
                <CardHeader>
                    <CardTitle className="text-base">Fields</CardTitle>
                </CardHeader>
                <CardContent className="grid gap-4">
                    <ol className="grid gap-2">
                        {(details.fields ?? []).map((field) => (
                            <li
                                key={field.id}
                                className="flex items-start justify-between gap-2 rounded-md border p-3 text-sm"
                            >
                                <div>
                                    <div className="font-medium">{field.name}</div>
                                    <div className="text-xs text-muted-foreground">
                                        {field.kind}
                                        {field.required ? ' · required' : ''}
                                        {field.options.length > 0 ? ` · ${field.options.join(', ')}` : ''}
                                    </div>
                                </div>
                                <Button
                                    size="sm"
                                    variant="ghost"
                                    onClick={() => remove(`${base(props)}/fields/${field.id}`, 'this field')}
                                >
                                    Remove<span className="sr-only"> {field.name}</span>
                                </Button>
                            </li>
                        ))}
                    </ol>
                    <Form
                        action={`${base(props)}/fields`}
                        method="post"
                        className="grid gap-3"
                        resetOnSuccess
                        options={{ preserveScroll: true }}
                    >
                        {({ errors, processing }) => (
                            <>
                                <div className="grid gap-3 sm:grid-cols-2">
                                    <Field label="Field name" htmlFor="field-name" error={errors.name}>
                                        <Input id="field-name" name="name" required />
                                    </Field>
                                    <Field label="Type" htmlFor="field-kind" error={errors.kind}>
                                        <Select
                                            id="field-kind"
                                            name="kind"
                                            value={kind}
                                            onChange={(event) => setKind(event.target.value)}
                                        >
                                            {(details.kinds ?? []).map((item) => (
                                                <option key={item} value={item}>
                                                    {item}
                                                </option>
                                            ))}
                                        </Select>
                                    </Field>
                                </div>
                                {kind === 'menu' ? (
                                    <Field
                                        label="Menu options (one per line)"
                                        htmlFor="field-options"
                                        error={errors.options}
                                    >
                                        <Textarea id="field-options" name="options" rows={3} />
                                    </Field>
                                ) : null}
                                <Field label="Help text" htmlFor="field-description" error={errors.description}>
                                    <Input id="field-description" name="description" />
                                </Field>
                                <Checkbox name="required" value="1" label="Required" />
                                <div>
                                    <Button type="submit" size="sm" disabled={processing}>
                                        Add field
                                    </Button>
                                </div>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>
            <Card>
                <CardHeader>
                    <CardTitle className="text-base">Export and import</CardTitle>
                </CardHeader>
                <CardContent className="grid gap-3 text-sm">
                    <a
                        href={`${base(props)}/database-export`}
                        className="inline-flex h-8 w-fit items-center gap-1 rounded-md border px-3 text-xs hover:bg-muted"
                    >
                        <Download className="h-3 w-3" aria-hidden="true" /> Export CSV
                    </a>
                    <Form
                        action={`${base(props)}/database-import`}
                        method="post"
                        className="flex flex-wrap items-end gap-2"
                        resetOnSuccess
                    >
                        {({ errors, processing }) => (
                            <>
                                <Field
                                    label="Import CSV"
                                    htmlFor="database-file"
                                    error={errors.file}
                                    hint="The header row names fields; file and image fields can't be imported."
                                >
                                    <Input id="database-file" name="file" type="file" accept=".csv,text/csv" required />
                                </Field>
                                <Button type="submit" size="sm" variant="outline" disabled={processing}>
                                    <Upload className="h-4 w-4" aria-hidden="true" /> Import
                                </Button>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>
        </>
    );
}

export function H5pSetup(props: SetupProps) {
    const { details } = props;
    return (
        <Card>
            <CardHeader>
                <CardTitle className="text-base">Package</CardTitle>
            </CardHeader>
            <CardContent className="grid gap-3 text-sm">
                {details.ready ? (
                    <p>
                        <Badge variant="success">Ready</Badge> {details.package_title ?? 'H5P content'} ·{' '}
                        {details.main_library} · {details.file_count} files
                    </p>
                ) : (
                    <p className="text-muted-foreground">No package uploaded yet.</p>
                )}
                <Form
                    action={`${base(props)}/package`}
                    method="post"
                    className="flex flex-wrap items-end gap-2"
                    resetOnSuccess
                >
                    {({ errors, processing }) => (
                        <>
                            <Field
                                label={details.ready ? 'Replace package (.h5p)' : 'Upload package (.h5p)'}
                                htmlFor="h5p-package"
                                error={errors.package}
                                hint="Export with its libraries included (for example from Lumi). Up to 40 MB."
                            >
                                <Input id="h5p-package" name="package" type="file" accept=".h5p,.zip" required />
                            </Field>
                            <Button type="submit" size="sm" disabled={processing}>
                                <Upload className="h-4 w-4" aria-hidden="true" /> Upload
                            </Button>
                        </>
                    )}
                </Form>
            </CardContent>
        </Card>
    );
}
