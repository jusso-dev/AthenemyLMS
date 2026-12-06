import { Form, Link } from '@inertiajs/react';
import { CheckCircle2, Circle } from 'lucide-react';
import { useState } from 'react';

import { PlanStatusBadge } from '@/components/badges/badge-medal';
import { CompetencyPicker } from '@/components/badges/competency-picker';
import type { Choice, PlanStatus } from '@/components/badges/types';
import { Badge } from '@/components/ui/badge';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Select, Textarea } from '@/components/ui/form';
import { PageHeader, Progress } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDate, formatDateTime, percent } from '@/lib/utils';

interface Row {
    id: number;
    short_name: string;
    id_number: string;
    description: string | null;
    framework: string;
    rating: number | null;
    rating_label: string | null;
    proficient: boolean;
    levels: { value: number; name: string; proficient: boolean }[];
    courses: { id: number; title: string; slug: string; enrolled: boolean; completed: boolean }[];
    evidence: {
        id: number;
        kind: string;
        rating: number | null;
        note: string | null;
        actor: string | null;
        created_at: string;
    }[];
}

interface Props {
    plan: {
        id: number;
        name: string;
        description: string | null;
        status: PlanStatus;
        due_at: string | null;
        review_requested_at: string | null;
        completed_at: string | null;
    };
    learner: { id: number; name: string; email: string };
    rows: Row[];
    proficient: number;
    total: number;
    comments: { id: number; author: string; body: string; created_at: string }[];
    reviewer: boolean;
    competencies: Choice[];
}

const evidenceLabel: Record<string, string> = {
    manual_rating: 'Rated by a teacher',
    course_completed: 'Completed a linked course',
    assessment_passed: 'Passed a linked assessment',
    lesson_completed: 'Completed a linked lesson',
    child_competencies: 'All child competencies proficient',
};

const transitions: Record<PlanStatus, { status: PlanStatus; label: string }[]> = {
    draft: [
        { status: 'active', label: 'Approve and start' },
        { status: 'in_review', label: 'Move to review' },
    ],
    in_review: [
        { status: 'active', label: 'Approve and start' },
        { status: 'draft', label: 'Send back to draft' },
    ],
    active: [
        { status: 'complete', label: 'Mark complete' },
        { status: 'draft', label: 'Return to draft' },
    ],
    complete: [{ status: 'active', label: 'Reopen' }],
};

function RatingForm({
    planId,
    learnerId,
    row,
    onDone,
}: {
    planId: number;
    learnerId: number;
    row: Row;
    onDone: () => void;
}) {
    return (
        <Form
            action={`/dashboard/learning-plans/${planId}/ratings`}
            method="post"
            options={{ preserveScroll: true }}
            onSuccess={onDone}
            className="mt-3 grid gap-3 rounded-md border p-3 md:grid-cols-[12rem_1fr_auto] md:items-end"
        >
            {({ errors, processing }) => (
                <>
                    <input type="hidden" name="user_id" value={learnerId} />
                    <input type="hidden" name="competency_id" value={row.id} />
                    <Field label="Rating" htmlFor={`rate-${row.id}`} error={errors.rating ?? errors.competency_id}>
                        <Select id={`rate-${row.id}`} name="rating" defaultValue={row.rating ?? ''} required>
                            {row.levels.map((level) => (
                                <option key={level.value} value={level.value}>
                                    {level.name}
                                    {level.proficient ? ' (proficient)' : ''}
                                </option>
                            ))}
                        </Select>
                    </Field>
                    <Field label="Evidence note" htmlFor={`note-${row.id}`} error={errors.note}>
                        <Textarea id={`note-${row.id}`} name="note" rows={1} maxLength={2000} />
                    </Field>
                    <div className="flex gap-2">
                        <Button type="submit" size="sm" disabled={processing}>
                            Save rating
                        </Button>
                        <Button size="sm" variant="ghost" onClick={onDone}>
                            Cancel
                        </Button>
                    </div>
                </>
            )}
        </Form>
    );
}

export default function Plan({ plan, learner, rows, proficient, total, comments, reviewer, competencies }: Props) {
    const [rating, setRating] = useState<number | null>(null);
    const [editing, setEditing] = useState(false);
    const base = `/dashboard/learning-plans/${plan.id}`;

    return (
        <AppLayout title={plan.name}>
            <PageHeader
                eyebrow={reviewer ? `Learning plan for ${learner.name}` : 'My learning plan'}
                title={plan.name}
                description={plan.description ?? undefined}
                actions={
                    <LinkButton
                        href={reviewer ? '/dashboard/learning-plans/templates' : '/dashboard/learning-plans'}
                        variant="outline"
                    >
                        {reviewer ? 'All plans' : 'My plans'}
                    </LinkButton>
                }
            />

            <Card className="mb-6">
                <CardContent className="grid gap-4 pt-6 md:grid-cols-[1fr_auto] md:items-center">
                    <div className="grid gap-2">
                        <div className="flex flex-wrap items-center gap-2 text-sm">
                            <PlanStatusBadge status={plan.status} />
                            {plan.due_at ? (
                                <span className="text-muted-foreground">Due {formatDate(plan.due_at)}</span>
                            ) : null}
                            {plan.completed_at ? (
                                <span className="text-muted-foreground">Completed {formatDate(plan.completed_at)}</span>
                            ) : null}
                        </div>
                        <div className="flex items-center gap-3">
                            <Progress value={percent(proficient, total)} label="Plan progress" className="max-w-md" />
                            <span className="text-sm tabular-nums">
                                {proficient} of {total} competencies proficient
                            </span>
                        </div>
                    </div>
                    <div className="flex flex-wrap gap-2">
                        {!reviewer && plan.status === 'draft' ? (
                            <Form action={`${base}/review-request`} method="post" options={{ preserveScroll: true }}>
                                {({ processing }) => (
                                    <Button type="submit" disabled={processing}>
                                        Request review
                                    </Button>
                                )}
                            </Form>
                        ) : null}
                        {!reviewer && plan.status === 'in_review' ? (
                            <p className="text-sm text-muted-foreground">
                                Review requested {formatDate(plan.review_requested_at)}
                            </p>
                        ) : null}
                        {reviewer
                            ? transitions[plan.status].map((transition) => (
                                  <Form
                                      key={transition.status}
                                      action={`${base}/status`}
                                      method="post"
                                      options={{ preserveScroll: true }}
                                  >
                                      {({ processing }) => (
                                          <>
                                              <input type="hidden" name="status" value={transition.status} />
                                              <Button
                                                  type="submit"
                                                  variant={
                                                      transition.status === 'active' || transition.status === 'complete'
                                                          ? 'default'
                                                          : 'outline'
                                                  }
                                                  disabled={processing}
                                              >
                                                  {transition.label}
                                              </Button>
                                          </>
                                      )}
                                  </Form>
                              ))
                            : null}
                    </div>
                </CardContent>
            </Card>

            <ol className="mb-6 grid gap-4" aria-label="Competencies in this plan">
                {rows.map((row) => (
                    <li key={row.id}>
                        <Card>
                            <CardContent className="grid gap-3 pt-6">
                                <div className="flex flex-wrap items-start gap-3">
                                    {row.proficient ? (
                                        <CheckCircle2
                                            className="mt-0.5 h-5 w-5 text-emerald-600"
                                            aria-label="Proficient"
                                        />
                                    ) : (
                                        <Circle
                                            className="mt-0.5 h-5 w-5 text-muted-foreground"
                                            aria-label="Not yet proficient"
                                        />
                                    )}
                                    <div className="min-w-0 flex-1">
                                        <h2 className="font-semibold">
                                            {row.short_name}{' '}
                                            <span className="font-mono text-xs font-normal text-muted-foreground">
                                                {row.id_number}
                                            </span>
                                        </h2>
                                        <p className="text-xs text-muted-foreground">{row.framework}</p>
                                        {row.description ? <p className="mt-1 text-sm">{row.description}</p> : null}
                                    </div>
                                    <Badge
                                        variant={
                                            row.proficient ? 'success' : row.rating_label ? 'warning' : 'secondary'
                                        }
                                    >
                                        {row.rating_label ?? 'Not yet rated'}
                                    </Badge>
                                    {reviewer && plan.status !== 'complete' ? (
                                        <Button
                                            size="sm"
                                            variant="outline"
                                            onClick={() => setRating(rating === row.id ? null : row.id)}
                                        >
                                            Rate<span className="sr-only"> {row.short_name}</span>
                                        </Button>
                                    ) : null}
                                </div>

                                {row.courses.length > 0 ? (
                                    <div>
                                        <h3 className="mb-1 text-xs font-semibold tracking-wide text-muted-foreground uppercase">
                                            Courses that build this
                                        </h3>
                                        <ul className="flex flex-wrap gap-2">
                                            {row.courses.map((course) => (
                                                <li key={course.id}>
                                                    <Link
                                                        href={
                                                            course.enrolled
                                                                ? `/learn/${course.slug}`
                                                                : `/courses/${course.slug}`
                                                        }
                                                        className="inline-flex items-center gap-1 rounded-md border px-2 py-1 text-sm hover:bg-muted"
                                                    >
                                                        {course.title}
                                                        {course.completed ? (
                                                            <Badge variant="success">Completed</Badge>
                                                        ) : course.enrolled ? (
                                                            <Badge variant="secondary">Enrolled</Badge>
                                                        ) : null}
                                                    </Link>
                                                </li>
                                            ))}
                                        </ul>
                                    </div>
                                ) : null}

                                {row.evidence.length > 0 ? (
                                    <details className="text-sm">
                                        <summary className="cursor-pointer text-muted-foreground">
                                            Evidence ({row.evidence.length})
                                        </summary>
                                        <ul className="mt-2 grid gap-1">
                                            {row.evidence.map((item) => (
                                                <li key={item.id} className="text-xs">
                                                    <span className="font-medium">
                                                        {evidenceLabel[item.kind] ?? item.kind}
                                                    </span>
                                                    {item.actor ? ` · ${item.actor}` : ''} ·{' '}
                                                    {formatDateTime(item.created_at)}
                                                    {item.note ? (
                                                        <div className="text-muted-foreground">{item.note}</div>
                                                    ) : null}
                                                </li>
                                            ))}
                                        </ul>
                                    </details>
                                ) : null}

                                {rating === row.id ? (
                                    <RatingForm
                                        planId={plan.id}
                                        learnerId={learner.id}
                                        row={row}
                                        onDone={() => setRating(null)}
                                    />
                                ) : null}
                            </CardContent>
                        </Card>
                    </li>
                ))}
            </ol>

            {reviewer && plan.status !== 'complete' ? (
                <Card className="mb-6">
                    <CardHeader className="flex-row items-center justify-between">
                        <CardTitle>Competencies on this plan</CardTitle>
                        <Button size="sm" variant="ghost" onClick={() => setEditing(!editing)}>
                            {editing ? 'Close' : 'Change'}
                        </Button>
                    </CardHeader>
                    {editing ? (
                        <CardContent>
                            <Form
                                action={base}
                                method="put"
                                options={{ preserveScroll: true }}
                                onSuccess={() => setEditing(false)}
                                className="grid gap-3"
                            >
                                {({ errors, processing }) => (
                                    <>
                                        <CompetencyPicker choices={competencies} selected={rows.map((row) => row.id)} />
                                        {errors.competency_ids ? (
                                            <p className="text-sm text-destructive" role="alert">
                                                {errors.competency_ids}
                                            </p>
                                        ) : null}
                                        <div>
                                            <Button type="submit" disabled={processing}>
                                                Save competencies
                                            </Button>
                                        </div>
                                    </>
                                )}
                            </Form>
                        </CardContent>
                    ) : null}
                </Card>
            ) : null}

            <Card>
                <CardHeader>
                    <CardTitle>Comments</CardTitle>
                    <CardDescription>
                        A conversation between {reviewer ? learner.name : 'you'} and the plan's reviewers.
                    </CardDescription>
                </CardHeader>
                <CardContent className="grid gap-4">
                    {comments.length > 0 ? (
                        <ul className="grid gap-3">
                            {comments.map((comment) => (
                                <li key={comment.id} className="rounded-md bg-muted/50 p-3 text-sm">
                                    <div className="mb-1 text-xs text-muted-foreground">
                                        <span className="font-medium text-foreground">{comment.author}</span> ·{' '}
                                        {formatDateTime(comment.created_at)}
                                    </div>
                                    <p className="whitespace-pre-line">{comment.body}</p>
                                </li>
                            ))}
                        </ul>
                    ) : null}
                    <Form
                        action={`${base}/comments`}
                        method="post"
                        options={{ preserveScroll: true }}
                        resetOnSuccess
                        className="grid gap-2"
                    >
                        {({ errors, processing }) => (
                            <>
                                <Field label="Add a comment" htmlFor="plan-comment" error={errors.body}>
                                    <Textarea id="plan-comment" name="body" rows={2} maxLength={4000} required />
                                </Field>
                                <div>
                                    <Button type="submit" variant="outline" disabled={processing}>
                                        Post comment
                                    </Button>
                                </div>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>
        </AppLayout>
    );
}
