import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import {
    assessmentTypeLabels,
    feedbackModeLabels,
    gradingMethodLabels,
    manageUrl,
    type Assessment,
    type AssessmentType,
    type BankRef,
    type CourseRef,
    type FeedbackMode,
    type GradingMethod,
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

export default function Form({ course, assessment, sections, banks, grade_categories }: Props) {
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
    });
    const { data, setData, errors, processing } = form;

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
