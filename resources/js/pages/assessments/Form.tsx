import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import {
    assessmentTypeLabels,
    feedbackModeLabels,
    gradingMethodLabels,
    manageUrl,
    moderationLabels,
    reopenLabels,
    type Assessment,
    type AssessmentType,
    type BankRef,
    type CourseRef,
    type FeedbackMode,
    type GradingMethod,
    type ModerationMethod,
    type ReopenMethod,
    type ReviewItem,
    type ReviewOptions,
    type ReviewTiming,
} from '@/components/assessments/types';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input, Select, Textarea } from '@/components/ui/form';
import { PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

interface Props {
    course: CourseRef;
    assessment: Assessment | null;
    sections: { id: number; title: string }[];
    banks: BankRef[];
    grade_categories: { id: number; name: string; weight: number }[];
    scales: { id: number; name: string; items: string[] }[];
}

const timings: { key: ReviewTiming; label: string }[] = [
    { key: 'during', label: 'During the attempt' },
    { key: 'immediately', label: 'Immediately after' },
    { key: 'open', label: 'Later, while open' },
    { key: 'closed', label: 'After it closes' },
];
const reviewItems: { key: ReviewItem; label: string }[] = [
    { key: 'correctness', label: 'Whether correct' },
    { key: 'marks', label: 'Marks' },
    { key: 'feedback', label: 'Feedback' },
    { key: 'answer', label: 'Right answer' },
];

function defaultReview(): ReviewOptions {
    const row = (on: boolean) => ({ correctness: on, marks: on, feedback: on, answer: on });
    return { during: row(false), immediately: row(true), open: row(true), closed: row(true) };
}

/** `<input type="datetime-local">` works in local time; the server wants RFC 3339 with an offset. */
function toLocalInput(value: string | null) {
    if (!value) return '';
    const date = new Date(value);
    const pad = (n: number) => String(n).padStart(2, '0');
    return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

function toIso(value: string) {
    return value ? new Date(value).toISOString() : null;
}

export default function Form({ course, assessment, sections, banks, grade_categories, scales }: Props) {
    const form = useForm({
        title: assessment?.title ?? '',
        description: assessment?.description ?? '',
        type: (assessment?.type ?? 'quiz') as AssessmentType,
        passing_score: assessment?.passing_score ?? 70,
        required_for_completion: assessment?.required_for_completion ?? false,
        max_attempts: assessment?.max_attempts?.toString() ?? '',
        time_limit_minutes: assessment?.time_limit_minutes?.toString() ?? '',
        feedback_mode: (assessment?.feedback_mode ?? 'immediate') as FeedbackMode,
        grading_method: (assessment?.grading_method ?? 'highest') as GradingMethod,
        shuffle_questions: assessment?.shuffle_questions ?? false,
        random_question_count: assessment?.random_question_count?.toString() ?? '',
        opens_at: toLocalInput(assessment?.opens_at ?? null),
        closes_at: toLocalInput(assessment?.closes_at ?? null),
        section_id: assessment?.section_id?.toString() ?? '',
        question_bank_id: assessment?.question_bank_id?.toString() ?? '',
        grade_category_id: assessment?.grade_category_id?.toString() ?? '',
        position: assessment?.position ?? 0,
        marking_workflow: assessment?.marking_workflow ?? false,
        moderation_method: (assessment?.moderation_method ?? 'moderator') as ModerationMethod,
        blind_marking: assessment?.blind_marking ?? false,
        team_submission: assessment?.team_submission ?? false,
        due_at: toLocalInput(assessment?.due_at ?? null),
        grading_due_at: toLocalInput(assessment?.grading_due_at ?? null),
        late_penalty_per_day: assessment?.late_penalty_per_day ?? 0,
        late_penalty_max: assessment?.late_penalty_max ?? 100,
        submission_statement: assessment?.submission_statement ?? '',
        word_limit: assessment?.word_limit?.toString() ?? '',
        accepted_file_types: (assessment?.accepted_file_types ?? []).join(', '),
        max_files: assessment?.max_files ?? 1,
        drafts_enabled: assessment?.drafts_enabled ?? false,
        reopen_method: (assessment?.reopen_method ?? 'attempt_limit') as ReopenMethod,
        scale_id: assessment?.scale_id?.toString() ?? '',
        grade_weight: assessment?.grade_weight ?? 1,
        grades_hidden_until: toLocalInput(assessment?.grades_hidden_until ?? null),
        questions_per_page: assessment?.questions_per_page ?? 0,
        use_review_matrix: Boolean(assessment?.review_options),
        review_options: assessment?.review_options ?? defaultReview(),
    });
    const { data, setData, errors, processing } = form;
    const err = errors as Record<string, string | undefined>;

    function submit(event: FormEvent) {
        event.preventDefault();
        form.transform((values) => ({
            ...values,
            opens_at: toIso(values.opens_at),
            closes_at: toIso(values.closes_at),
            max_attempts: values.max_attempts || null,
            time_limit_minutes: values.time_limit_minutes || null,
            random_question_count: values.random_question_count || null,
            section_id: values.section_id || null,
            question_bank_id: values.question_bank_id || null,
            grade_category_id: values.grade_category_id || null,
            due_at: toIso(values.due_at),
            grading_due_at: toIso(values.grading_due_at),
            grades_hidden_until: toIso(values.grades_hidden_until),
            word_limit: values.word_limit || null,
            scale_id: values.scale_id || null,
            submission_statement: values.submission_statement || null,
            accepted_file_types: values.accepted_file_types
                .split(/[\s,]+/)
                .map((ext) => ext.trim())
                .filter(Boolean),
            review_options: values.use_review_matrix ? values.review_options : null,
        }));
        if (assessment) form.put(manageUrl(course, `/assessments/${assessment.id}`));
        else form.post(manageUrl(course, '/assessments'));
    }

    return (
        <AppLayout title={assessment ? `Edit ${assessment.title}` : 'New assessment'}>
            <PageHeader eyebrow={course.title} title={assessment ? 'Edit assessment' : 'New assessment'} />

            <form onSubmit={submit} className="grid max-w-3xl gap-6">
                <Card>
                    <CardHeader>
                        <CardTitle>Basics</CardTitle>
                    </CardHeader>
                    <CardContent className="grid gap-4">
                        <Field label="Title" htmlFor="title" error={errors.title}>
                            <Input
                                id="title"
                                value={data.title}
                                onChange={(e) => setData('title', e.target.value)}
                                required
                            />
                        </Field>
                        <Field label="Instructions" htmlFor="description" error={errors.description}>
                            <Textarea
                                id="description"
                                value={data.description}
                                onChange={(e) => setData('description', e.target.value)}
                            />
                        </Field>
                        <div className="grid gap-4 sm:grid-cols-2">
                            <Field
                                label="Type"
                                htmlFor="type"
                                error={errors.type}
                                hint="Assignments collect text or file submissions for manual grading."
                            >
                                <Select
                                    id="type"
                                    value={data.type}
                                    onChange={(e) => setData('type', e.target.value as AssessmentType)}
                                >
                                    {Object.entries(assessmentTypeLabels).map(([value, label]) => (
                                        <option key={value} value={value}>
                                            {label}
                                        </option>
                                    ))}
                                </Select>
                            </Field>
                            <Field label="Course section" htmlFor="section_id" error={errors.section_id}>
                                <Select
                                    id="section_id"
                                    value={data.section_id}
                                    onChange={(e) => setData('section_id', e.target.value)}
                                >
                                    <option value="">Not placed in a section</option>
                                    {sections.map((section) => (
                                        <option key={section.id} value={section.id}>
                                            {section.title}
                                        </option>
                                    ))}
                                </Select>
                            </Field>
                        </div>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>Grading</CardTitle>
                    </CardHeader>
                    <CardContent className="grid gap-4">
                        <div className="grid gap-4 sm:grid-cols-2">
                            <Field label="Passing score (%)" htmlFor="passing_score" error={errors.passing_score}>
                                <Input
                                    id="passing_score"
                                    type="number"
                                    min={0}
                                    max={100}
                                    value={data.passing_score}
                                    onChange={(e) => setData('passing_score', Number(e.target.value))}
                                />
                            </Field>
                            <Field label="Course grade uses" htmlFor="grading_method" error={errors.grading_method}>
                                <Select
                                    id="grading_method"
                                    value={data.grading_method}
                                    onChange={(e) => setData('grading_method', e.target.value as GradingMethod)}
                                >
                                    {Object.entries(gradingMethodLabels).map(([value, label]) => (
                                        <option key={value} value={value}>
                                            {label}
                                        </option>
                                    ))}
                                </Select>
                            </Field>
                        </div>
                        <Field label="Show results and answers" htmlFor="feedback_mode" error={errors.feedback_mode}>
                            <Select
                                id="feedback_mode"
                                value={data.feedback_mode}
                                onChange={(e) => setData('feedback_mode', e.target.value as FeedbackMode)}
                            >
                                {Object.entries(feedbackModeLabels).map(([value, label]) => (
                                    <option key={value} value={value}>
                                        {label}
                                    </option>
                                ))}
                            </Select>
                        </Field>
                        <Checkbox
                            label="Learners must pass this to complete the course"
                            checked={data.required_for_completion}
                            onChange={(e) => setData('required_for_completion', e.target.checked)}
                        />
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>Attempts and timing</CardTitle>
                    </CardHeader>
                    <CardContent className="grid gap-4">
                        <div className="grid gap-4 sm:grid-cols-2">
                            <Field
                                label="Maximum attempts"
                                htmlFor="max_attempts"
                                error={errors.max_attempts}
                                hint="Leave blank for unlimited."
                            >
                                <Input
                                    id="max_attempts"
                                    type="number"
                                    min={1}
                                    value={data.max_attempts}
                                    onChange={(e) => setData('max_attempts', e.target.value)}
                                />
                            </Field>
                            <Field
                                label="Time limit (minutes)"
                                htmlFor="time_limit_minutes"
                                error={errors.time_limit_minutes}
                                hint="Leave blank for untimed."
                            >
                                <Input
                                    id="time_limit_minutes"
                                    type="number"
                                    min={1}
                                    value={data.time_limit_minutes}
                                    onChange={(e) => setData('time_limit_minutes', e.target.value)}
                                />
                            </Field>
                            <Field label="Opens" htmlFor="opens_at" error={errors.opens_at}>
                                <Input
                                    id="opens_at"
                                    type="datetime-local"
                                    value={data.opens_at}
                                    onChange={(e) => setData('opens_at', e.target.value)}
                                />
                            </Field>
                            <Field
                                label="Closes"
                                htmlFor="closes_at"
                                error={errors.closes_at}
                                hint="Timed attempts never run past this."
                            >
                                <Input
                                    id="closes_at"
                                    type="datetime-local"
                                    value={data.closes_at}
                                    onChange={(e) => setData('closes_at', e.target.value)}
                                />
                            </Field>
                        </div>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>Question selection</CardTitle>
                    </CardHeader>
                    <CardContent className="grid gap-4">
                        <Checkbox
                            label="Shuffle question order for each attempt"
                            checked={data.shuffle_questions}
                            onChange={(e) => setData('shuffle_questions', e.target.checked)}
                        />
                        <div className="grid gap-4 sm:grid-cols-2">
                            <Field
                                label="Questions per attempt"
                                htmlFor="random_question_count"
                                error={errors.random_question_count}
                                hint="Draw this many at random from this assessment's questions and the linked bank. Leave blank to use every question."
                            >
                                <Input
                                    id="random_question_count"
                                    type="number"
                                    min={1}
                                    value={data.random_question_count}
                                    onChange={(e) => setData('random_question_count', e.target.value)}
                                />
                            </Field>
                            <Field
                                label="Linked question bank"
                                htmlFor="question_bank_id"
                                error={errors.question_bank_id}
                                hint="Each attempt draws from the bank's current questions when it starts."
                            >
                                <Select
                                    id="question_bank_id"
                                    value={data.question_bank_id}
                                    onChange={(e) => setData('question_bank_id', e.target.value)}
                                >
                                    <option value="">None</option>
                                    {banks.map((bank) => (
                                        <option key={bank.id} value={bank.id}>
                                            {bank.title}
                                            {bank.shared ? ' (shared)' : ''}
                                        </option>
                                    ))}
                                </Select>
                            </Field>
                            <Field
                                label="Grade category"
                                htmlFor="grade_category_id"
                                error={(errors as Record<string, string | undefined>).grade_category_id}
                            >
                                <Select
                                    id="grade_category_id"
                                    value={data.grade_category_id}
                                    onChange={(e) => setData('grade_category_id', e.target.value)}
                                >
                                    <option value="">Uncategorised</option>
                                    {grade_categories.map((category) => (
                                        <option key={category.id} value={category.id}>
                                            {category.name} ({category.weight}%)
                                        </option>
                                    ))}
                                </Select>
                            </Field>
                        </div>
                    </CardContent>
                </Card>

                {data.type === 'assignment' ? (
                    <Card>
                        <CardHeader>
                            <CardTitle>Submission settings</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-4">
                            <div className="grid gap-4 sm:grid-cols-2">
                                <Field
                                    label="Due"
                                    htmlFor="due_at"
                                    error={err.due_at}
                                    hint="Work after this is marked late."
                                >
                                    <Input
                                        id="due_at"
                                        type="datetime-local"
                                        value={data.due_at}
                                        onChange={(e) => setData('due_at', e.target.value)}
                                    />
                                </Field>
                                <Field
                                    label="Grading due"
                                    htmlFor="grading_due_at"
                                    error={err.grading_due_at}
                                    hint="A reminder for markers."
                                >
                                    <Input
                                        id="grading_due_at"
                                        type="datetime-local"
                                        value={data.grading_due_at}
                                        onChange={(e) => setData('grading_due_at', e.target.value)}
                                    />
                                </Field>
                                <Field
                                    label="Late penalty per day (points)"
                                    htmlFor="late_penalty_per_day"
                                    error={err.late_penalty_per_day}
                                >
                                    <Input
                                        id="late_penalty_per_day"
                                        type="number"
                                        min={0}
                                        max={100}
                                        value={data.late_penalty_per_day}
                                        onChange={(e) => setData('late_penalty_per_day', Number(e.target.value))}
                                    />
                                </Field>
                                <Field
                                    label="Maximum late penalty (points)"
                                    htmlFor="late_penalty_max"
                                    error={err.late_penalty_max}
                                >
                                    <Input
                                        id="late_penalty_max"
                                        type="number"
                                        min={0}
                                        max={100}
                                        value={data.late_penalty_max}
                                        onChange={(e) => setData('late_penalty_max', Number(e.target.value))}
                                    />
                                </Field>
                                <Field
                                    label="Word limit"
                                    htmlFor="word_limit"
                                    error={err.word_limit}
                                    hint="Leave blank for no limit."
                                >
                                    <Input
                                        id="word_limit"
                                        type="number"
                                        min={1}
                                        value={data.word_limit}
                                        onChange={(e) => setData('word_limit', e.target.value)}
                                    />
                                </Field>
                                <Field label="Maximum files" htmlFor="max_files" error={err.max_files}>
                                    <Input
                                        id="max_files"
                                        type="number"
                                        min={1}
                                        max={20}
                                        value={data.max_files}
                                        onChange={(e) => setData('max_files', Number(e.target.value))}
                                    />
                                </Field>
                                <Field
                                    label="Accepted file types"
                                    htmlFor="accepted_file_types"
                                    error={err.accepted_file_types}
                                    hint="Comma-separated, e.g. pdf, docx. Blank accepts any supported type."
                                >
                                    <Input
                                        id="accepted_file_types"
                                        value={data.accepted_file_types}
                                        onChange={(e) => setData('accepted_file_types', e.target.value)}
                                    />
                                </Field>
                                <Field
                                    label="Learners can submit again"
                                    htmlFor="reopen_method"
                                    error={err.reopen_method}
                                >
                                    <Select
                                        id="reopen_method"
                                        value={data.reopen_method}
                                        onChange={(e) => setData('reopen_method', e.target.value as ReopenMethod)}
                                    >
                                        {Object.entries(reopenLabels).map(([value, label]) => (
                                            <option key={value} value={value}>
                                                {label}
                                            </option>
                                        ))}
                                    </Select>
                                </Field>
                            </div>
                            <Field
                                label="Submission statement"
                                htmlFor="submission_statement"
                                error={err.submission_statement}
                                hint="Learners must tick this before handing in, e.g. an academic integrity declaration."
                            >
                                <Textarea
                                    id="submission_statement"
                                    value={data.submission_statement}
                                    onChange={(e) => setData('submission_statement', e.target.value)}
                                    className="min-h-16"
                                />
                            </Field>
                            <Checkbox
                                label="Let learners save drafts before submitting"
                                checked={data.drafts_enabled}
                                onChange={(e) => setData('drafts_enabled', e.target.checked)}
                            />
                            <Checkbox
                                label="Group submission: each team hands in once and shares the grade"
                                checked={data.team_submission}
                                onChange={(e) => setData('team_submission', e.target.checked)}
                            />
                        </CardContent>
                    </Card>
                ) : null}

                <Card>
                    <CardHeader>
                        <CardTitle>Marking</CardTitle>
                    </CardHeader>
                    <CardContent className="grid gap-4">
                        <Checkbox
                            label="Use a marking workflow: marks stay hidden until released"
                            checked={data.marking_workflow}
                            onChange={(e) => setData('marking_workflow', e.target.checked)}
                        />
                        {data.marking_workflow ? (
                            <Field
                                label="With several markers"
                                htmlFor="moderation_method"
                                error={err.moderation_method}
                            >
                                <Select
                                    id="moderation_method"
                                    value={data.moderation_method}
                                    onChange={(e) => setData('moderation_method', e.target.value as ModerationMethod)}
                                >
                                    {Object.entries(moderationLabels).map(([value, label]) => (
                                        <option key={value} value={value}>
                                            {label}
                                        </option>
                                    ))}
                                </Select>
                            </Field>
                        ) : null}
                        <Checkbox
                            label="Blind marking: hide learner names from markers until revealed"
                            checked={data.blind_marking}
                            onChange={(e) => setData('blind_marking', e.target.checked)}
                        />
                        <div className="grid gap-4 sm:grid-cols-2">
                            <Field
                                label="Grade with a scale"
                                htmlFor="scale_id"
                                error={err.scale_id}
                                hint="Instead of a percentage."
                            >
                                <Select
                                    id="scale_id"
                                    value={data.scale_id}
                                    onChange={(e) => setData('scale_id', e.target.value)}
                                >
                                    <option value="">Percentage</option>
                                    {scales.map((scale) => (
                                        <option key={scale.id} value={scale.id}>
                                            {scale.name} ({scale.items.join(' / ')})
                                        </option>
                                    ))}
                                </Select>
                            </Field>
                            <Field
                                label="Weight in category"
                                htmlFor="grade_weight"
                                error={err.grade_weight}
                                hint="Used by weighted-mean categories."
                            >
                                <Input
                                    id="grade_weight"
                                    type="number"
                                    min={0}
                                    max={1000}
                                    value={data.grade_weight}
                                    onChange={(e) => setData('grade_weight', Number(e.target.value))}
                                />
                            </Field>
                            <Field
                                label="Hide grades until"
                                htmlFor="grades_hidden_until"
                                error={err.grades_hidden_until}
                            >
                                <Input
                                    id="grades_hidden_until"
                                    type="datetime-local"
                                    value={data.grades_hidden_until}
                                    onChange={(e) => setData('grades_hidden_until', e.target.value)}
                                />
                            </Field>
                        </div>
                    </CardContent>
                </Card>

                {data.type !== 'assignment' ? (
                    <Card>
                        <CardHeader>
                            <CardTitle>Layout and review</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-4">
                            <Field
                                label="Questions per page"
                                htmlFor="questions_per_page"
                                error={err.questions_per_page}
                                hint="0 shows every question on one page."
                            >
                                <Input
                                    id="questions_per_page"
                                    type="number"
                                    min={0}
                                    max={100}
                                    className="w-32"
                                    value={data.questions_per_page}
                                    onChange={(e) => setData('questions_per_page', Number(e.target.value))}
                                />
                            </Field>
                            <Checkbox
                                label="Choose exactly what learners see, and when"
                                checked={data.use_review_matrix}
                                onChange={(e) => setData('use_review_matrix', e.target.checked)}
                            />
                            {data.use_review_matrix ? (
                                <table className="w-full text-sm" aria-label="Review options">
                                    <thead>
                                        <tr>
                                            <th className="py-1 text-left font-medium" />
                                            {reviewItems.map((item) => (
                                                <th key={item.key} className="py-1 text-center font-medium">
                                                    {item.label}
                                                </th>
                                            ))}
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {timings.map((timing) => (
                                            <tr key={timing.key} className="border-t">
                                                <th scope="row" className="py-2 text-left font-normal">
                                                    {timing.label}
                                                </th>
                                                {reviewItems.map((item) => (
                                                    <td key={item.key} className="text-center">
                                                        <input
                                                            type="checkbox"
                                                            className="h-4 w-4 accent-[var(--primary)]"
                                                            aria-label={`${item.label} ${timing.label.toLowerCase()}`}
                                                            checked={data.review_options[timing.key][item.key]}
                                                            onChange={(e) =>
                                                                setData('review_options', {
                                                                    ...data.review_options,
                                                                    [timing.key]: {
                                                                        ...data.review_options[timing.key],
                                                                        [item.key]: e.target.checked,
                                                                    },
                                                                })
                                                            }
                                                        />
                                                    </td>
                                                ))}
                                            </tr>
                                        ))}
                                    </tbody>
                                </table>
                            ) : null}
                        </CardContent>
                    </Card>
                ) : null}

                <div className="flex gap-2">
                    <Button type="submit" disabled={processing}>
                        {processing ? 'Saving…' : assessment ? 'Save changes' : 'Create assessment'}
                    </Button>
                    <LinkButton
                        variant="ghost"
                        href={
                            assessment
                                ? manageUrl(course, `/assessments/${assessment.id}`)
                                : manageUrl(course, '/assessments')
                        }
                    >
                        Cancel
                    </LinkButton>
                </div>
            </form>
        </AppLayout>
    );
}
