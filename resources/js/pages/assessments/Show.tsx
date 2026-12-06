import { Form, router } from '@inertiajs/react';
import { ArrowDown, ArrowUp, BarChart3, CalendarClock, Eye, Pencil, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { CourseTabs } from '@/components/assessments/course-tabs';
import { QuestionEditor } from '@/components/assessments/question-editor';
import { QuestionSummary } from '@/components/assessments/question-summary';
import {
    assessmentTypeLabels,
    feedbackModeLabels,
    gradingMethodLabels,
    learnUrl,
    manageUrl,
    type Assessment,
    type AuthoredQuestion,
    type BankRef,
    type CourseRef,
    type RubricCriterion,
} from '@/components/assessments/types';
import { Badge } from '@/components/ui/badge';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, Select } from '@/components/ui/form';
import { EmptyState, PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface Props {
    course: CourseRef;
    assessment: Assessment;
    questions: AuthoredQuestion[];
    rubric: RubricCriterion[];
    awaiting_grading: number;
    banks: BankRef[];
    outcomes: { id: number; short_name: string; full_name: string }[];
    linked_outcomes: number[];
}

export default function Show({
    course,
    assessment,
    questions,
    rubric,
    awaiting_grading,
    banks,
    outcomes,
    linked_outcomes,
}: Props) {
    const [editing, setEditing] = useState<number | null>(null);
    const base = manageUrl(course, `/assessments/${assessment.id}`);
    const isAssignment = assessment.type === 'assignment';

    function move(index: number, delta: number) {
        const ids = questions.map((q) => q.id);
        const [moved] = ids.splice(index, 1);
        ids.splice(index + delta, 0, moved);
        router.put(`${base}/question-order`, { question_ids: ids }, { preserveScroll: true });
    }

    function destroy() {
        if (window.confirm(`Delete "${assessment.title}" and all of its submissions?`)) {
            router.delete(base);
        }
    }

    return (
        <AppLayout title={assessment.title}>
            <PageHeader
                eyebrow={`${course.title} · ${assessmentTypeLabels[assessment.type]}`}
                title={assessment.title}
                description={assessment.description ?? undefined}
                actions={
                    <>
                        <LinkButton variant="outline" href={learnUrl(course, assessment.id)}>
                            <Eye className="h-4 w-4" /> Preview
                        </LinkButton>
                        <LinkButton variant="outline" href={`${base}/edit`}>
                            <Pencil className="h-4 w-4" /> Settings
                        </LinkButton>
                        <LinkButton variant="outline" href={`${base}/overrides`}>
                            <CalendarClock className="h-4 w-4" /> Overrides
                        </LinkButton>
                        {!isAssignment ? (
                            <LinkButton variant="outline" href={`${base}/statistics`}>
                                <BarChart3 className="h-4 w-4" /> Statistics
                            </LinkButton>
                        ) : null}
                        <Button variant="destructive" onClick={destroy}>
                            <Trash2 className="h-4 w-4" /> Delete
                        </Button>
                    </>
                }
            />
            <CourseTabs course={course} active="assessments" />

            <div className="mb-6 flex flex-wrap gap-2 text-xs">
                <Badge variant="outline">Pass at {assessment.passing_score}%</Badge>
                <Badge variant="outline">{gradingMethodLabels[assessment.grading_method]}</Badge>
                <Badge variant="outline">Feedback: {feedbackModeLabels[assessment.feedback_mode]}</Badge>
                <Badge variant="outline">
                    {assessment.max_attempts ? `${assessment.max_attempts} attempts` : 'Unlimited attempts'}
                </Badge>
                {assessment.time_limit_minutes ? (
                    <Badge variant="outline">{assessment.time_limit_minutes} min</Badge>
                ) : null}
                {assessment.closes_at ? (
                    <Badge variant="outline">Closes {formatDateTime(assessment.closes_at)}</Badge>
                ) : null}
                {assessment.required_for_completion ? <Badge variant="gold">Required for completion</Badge> : null}
                {assessment.marking_workflow ? <Badge variant="outline">Marking workflow</Badge> : null}
                {assessment.blind_marking ? (
                    <Badge variant="outline">
                        {assessment.identities_revealed_at ? 'Identities revealed' : 'Blind marking'}
                    </Badge>
                ) : null}
                {assessment.team_submission ? <Badge variant="outline">Group submission</Badge> : null}
                {assessment.due_at ? <Badge variant="outline">Due {formatDateTime(assessment.due_at)}</Badge> : null}
                {awaiting_grading ? (
                    <LinkButton size="sm" variant="gold" href={manageUrl(course, '/grading')}>
                        {awaiting_grading} awaiting grading
                    </LinkButton>
                ) : null}
            </div>

            <div className="grid gap-6 lg:grid-cols-[1fr_22rem]">
                <section aria-labelledby="questions-heading" className="grid content-start gap-4">
                    <h2 id="questions-heading" className="font-serif text-lg font-semibold">
                        Questions ({questions.length})
                    </h2>
                    {questions.length === 0 ? (
                        <EmptyState
                            title={isAssignment ? 'No questions — that is fine' : 'No questions yet'}
                            description={
                                isAssignment
                                    ? 'Learners can hand in a text response and a file. Add questions only if you want them answered too.'
                                    : 'Add questions below, or import them from a question bank.'
                            }
                        />
                    ) : null}
                    {questions.map((question, index) => (
                        <Card key={question.id}>
                            <CardContent className="pt-6">
                                {editing === question.id ? (
                                    <QuestionEditor
                                        action={`${base}/questions/${question.id}`}
                                        question={question}
                                        onDone={() => setEditing(null)}
                                    />
                                ) : (
                                    <div className="flex gap-4">
                                        <div className="min-w-0 flex-1">
                                            <QuestionSummary question={question} index={index} />
                                        </div>
                                        <div className="flex shrink-0 flex-col gap-1">
                                            <Button
                                                variant="ghost"
                                                size="icon"
                                                aria-label="Move up"
                                                disabled={index === 0}
                                                onClick={() => move(index, -1)}
                                            >
                                                <ArrowUp className="h-4 w-4" />
                                            </Button>
                                            <Button
                                                variant="ghost"
                                                size="icon"
                                                aria-label="Move down"
                                                disabled={index === questions.length - 1}
                                                onClick={() => move(index, 1)}
                                            >
                                                <ArrowDown className="h-4 w-4" />
                                            </Button>
                                            <Button
                                                variant="ghost"
                                                size="icon"
                                                aria-label="Edit question"
                                                onClick={() => setEditing(question.id)}
                                            >
                                                <Pencil className="h-4 w-4" />
                                            </Button>
                                            <Button
                                                variant="ghost"
                                                size="icon"
                                                aria-label="Delete question"
                                                onClick={() =>
                                                    window.confirm('Delete this question?') &&
                                                    router.delete(`${base}/questions/${question.id}`, {
                                                        preserveScroll: true,
                                                    })
                                                }
                                            >
                                                <Trash2 className="h-4 w-4" />
                                            </Button>
                                        </div>
                                    </div>
                                )}
                            </CardContent>
                        </Card>
                    ))}

                    <Card>
                        <CardHeader>
                            <CardTitle>Add a question</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <QuestionEditor action={`${base}/questions`} />
                        </CardContent>
                    </Card>
                </section>

                <aside className="grid content-start gap-6">
                    <Card>
                        <CardHeader>
                            <CardTitle>Import from a bank</CardTitle>
                            <CardDescription>
                                Questions are copied, so later bank edits never change graded attempts.
                            </CardDescription>
                        </CardHeader>
                        <CardContent>
                            {banks.length === 0 ? (
                                <p className="text-sm text-muted-foreground">
                                    No question banks yet.{' '}
                                    <a
                                        className="text-primary hover:underline"
                                        href={manageUrl(course, '/question-banks')}
                                    >
                                        Create one
                                    </a>
                                    .
                                </p>
                            ) : (
                                <Form
                                    action={`${base}/bank-imports`}
                                    method="post"
                                    options={{ preserveScroll: true }}
                                    className="grid gap-3"
                                >
                                    {({ errors, processing }) => (
                                        <>
                                            <Field
                                                label="Question bank"
                                                htmlFor="question_bank_id"
                                                error={errors.question_bank_id}
                                            >
                                                <Select
                                                    id="question_bank_id"
                                                    name="question_bank_id"
                                                    defaultValue={assessment.question_bank_id ?? banks[0].id}
                                                >
                                                    {banks.map((bank) => (
                                                        <option key={bank.id} value={bank.id}>
                                                            {bank.title}
                                                            {bank.shared ? ' (shared)' : ''}
                                                        </option>
                                                    ))}
                                                </Select>
                                            </Field>
                                            <Button type="submit" variant="outline" disabled={processing}>
                                                Import all questions
                                            </Button>
                                        </>
                                    )}
                                </Form>
                            )}
                        </CardContent>
                    </Card>

                    <RubricPanel base={base} rubric={rubric} />

                    {outcomes.length ? (
                        <Card>
                            <CardHeader>
                                <CardTitle>Outcomes</CardTitle>
                                <CardDescription>Outcomes this assessment provides evidence for.</CardDescription>
                            </CardHeader>
                            <CardContent>
                                <Form
                                    action={`${base}/outcomes`}
                                    method="put"
                                    options={{ preserveScroll: true }}
                                    transform={(data) => ({
                                        outcome_ids: outcomes
                                            .filter((o) => data[`outcome_${o.id}`] === 'on')
                                            .map((o) => o.id),
                                    })}
                                    className="grid gap-2"
                                >
                                    {({ processing }) => (
                                        <>
                                            {outcomes.map((outcome) => (
                                                <label key={outcome.id} className="flex items-start gap-2 text-sm">
                                                    <input
                                                        type="checkbox"
                                                        name={`outcome_${outcome.id}`}
                                                        defaultChecked={linked_outcomes.includes(outcome.id)}
                                                        className="mt-0.5 h-4 w-4 accent-[var(--primary)]"
                                                    />
                                                    <span>
                                                        <span className="font-medium">{outcome.short_name}</span>{' '}
                                                        <span className="text-muted-foreground">
                                                            {outcome.full_name}
                                                        </span>
                                                    </span>
                                                </label>
                                            ))}
                                            <Button type="submit" variant="outline" size="sm" disabled={processing}>
                                                Save outcomes
                                            </Button>
                                        </>
                                    )}
                                </Form>
                            </CardContent>
                        </Card>
                    ) : null}
                </aside>
            </div>
        </AppLayout>
    );
}

function RubricPanel({ base, rubric }: { base: string; rubric: RubricCriterion[] }) {
    const total = rubric.reduce((sum, criterion) => sum + criterion.points, 0);

    return (
        <Card>
            <CardHeader>
                <CardTitle>Rubric</CardTitle>
                <CardDescription>
                    {rubric.length
                        ? `${total} points across ${rubric.length} criteria.`
                        : 'Optional. Grade assignments against criteria.'}
                </CardDescription>
            </CardHeader>
            <CardContent className="grid gap-3">
                {rubric.map((criterion) => (
                    <div
                        key={criterion.id}
                        className="flex items-start justify-between gap-2 rounded-md border px-3 py-2 text-sm"
                    >
                        <div>
                            <div className="font-medium">{criterion.title}</div>
                            {criterion.description ? (
                                <div className="text-xs text-muted-foreground">{criterion.description}</div>
                            ) : null}
                        </div>
                        <div className="flex items-center gap-1">
                            <Badge variant="secondary">{criterion.points} pts</Badge>
                            <Button
                                variant="ghost"
                                size="icon"
                                aria-label={`Remove ${criterion.title}`}
                                onClick={() =>
                                    router.delete(`${base}/rubric-criteria/${criterion.id}`, { preserveScroll: true })
                                }
                            >
                                <Trash2 className="h-4 w-4" />
                            </Button>
                        </div>
                    </div>
                ))}
                <Form
                    action={`${base}/rubric-criteria`}
                    method="post"
                    resetOnSuccess
                    options={{ preserveScroll: true }}
                    className="grid gap-2"
                >
                    {({ errors, processing }) => (
                        <>
                            <Field label="Criterion" htmlFor="criterion-title" error={errors.title}>
                                <Input id="criterion-title" name="title" required />
                            </Field>
                            <Field label="Points" htmlFor="criterion-points" error={errors.points}>
                                <Input
                                    id="criterion-points"
                                    name="points"
                                    type="number"
                                    min={1}
                                    defaultValue={5}
                                    required
                                />
                            </Field>
                            <Button type="submit" variant="outline" size="sm" disabled={processing}>
                                Add criterion
                            </Button>
                        </>
                    )}
                </Form>
            </CardContent>
        </Card>
    );
}
