import { Form, Link, router } from '@inertiajs/react';
import { Network, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { CourseNav } from '@/components/authoring/course-nav';
import type { CourseStatus } from '@/components/authoring/types';
import type { Choice } from '@/components/badges/types';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, Select, Textarea } from '@/components/ui/form';
import { EmptyState, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { percent } from '@/lib/utils';

interface Cell {
    rating: number | null;
    label: string | null;
    proficient: boolean;
}

interface Props {
    course: { id: number; slug: string; title: string; status: CourseStatus };
    breakdown: {
        competencies: {
            id: number;
            short_name: string;
            id_number: string;
            framework: string;
            rule_outcome: 'complete' | 'evidence';
            proficient: number;
            levels: { value: number; name: string; proficient: boolean }[];
        }[];
        learners: { id: number; name: string; email: string; ratings: Record<string, Cell> }[];
    };
    activities: {
        id: number;
        competency_id: number;
        activity: string;
        kind: 'assessment' | 'lesson';
        rule_outcome: 'complete' | 'evidence';
        min_score: number | null;
    }[];
    available: Choice[];
    assessments: Choice[];
    lessons: Choice[];
    outcomes: [string, string][];
    has_organization: boolean;
}

export default function CourseCompetencies({
    course,
    breakdown,
    activities,
    available,
    assessments,
    lessons,
    outcomes,
    has_organization,
}: Props) {
    const base = `/dashboard/courses/${course.slug}`;
    const [kind, setKind] = useState<'assessment' | 'lesson'>('assessment');
    const [rating, setRating] = useState<{ learner: number; competency: number } | null>(null);
    const linked = breakdown.competencies;
    const unlinked = available.filter((choice) => !linked.some((competency) => competency.id === choice.id));
    const outcomeLabel = Object.fromEntries(outcomes);

    return (
        <AppLayout title={`${course.title} · Competencies`}>
            <CourseNav course={course} />

            {!has_organization ? (
                <EmptyState
                    icon={<Network className="h-8 w-8" />}
                    title="Competencies need an organisation"
                    description="Move this course into an organisation to link it to competency frameworks."
                />
            ) : (
                <>
                    <Card className="mb-6">
                        <CardHeader>
                            <CardTitle>Linked competencies</CardTitle>
                            <CardDescription>
                                When a learner completes the course, each competency is marked proficient or gets the
                                completion recorded as evidence.{' '}
                                <Link href="/dashboard/competencies" className="underline">
                                    Manage frameworks
                                </Link>
                            </CardDescription>
                        </CardHeader>
                        <CardContent className="grid gap-4">
                            {linked.length === 0 ? (
                                <p className="text-sm text-muted-foreground">No competencies linked yet.</p>
                            ) : (
                                <ul className="divide-y rounded-md border">
                                    {linked.map((competency) => (
                                        <li
                                            key={competency.id}
                                            className="flex flex-wrap items-center gap-2 px-3 py-2 text-sm"
                                        >
                                            <span className="font-mono text-xs text-muted-foreground">
                                                {competency.id_number}
                                            </span>
                                            <span className="font-medium">{competency.short_name}</span>
                                            <span className="text-xs text-muted-foreground">
                                                {competency.framework}
                                            </span>
                                            <Badge variant="outline">{outcomeLabel[competency.rule_outcome]}</Badge>
                                            <span className="ml-auto text-xs text-muted-foreground tabular-nums">
                                                {competency.proficient}/{breakdown.learners.length} proficient
                                            </span>
                                            <Button
                                                variant="ghost"
                                                size="icon"
                                                aria-label={`Unlink ${competency.short_name}`}
                                                onClick={() =>
                                                    router.delete(`${base}/competencies/${competency.id}`, {
                                                        preserveScroll: true,
                                                    })
                                                }
                                            >
                                                <Trash2 className="h-4 w-4" />
                                            </Button>
                                        </li>
                                    ))}
                                </ul>
                            )}
                            <Form
                                action={`${base}/competencies`}
                                method="post"
                                options={{ preserveScroll: true }}
                                className="flex flex-wrap items-end gap-3"
                            >
                                {({ errors, processing }) => (
                                    <>
                                        <Field
                                            label="Competency"
                                            htmlFor="link-competency"
                                            error={errors.competency_id}
                                            className="min-w-64 flex-1"
                                        >
                                            <Select id="link-competency" name="competency_id" required defaultValue="">
                                                <option value="" disabled>
                                                    {unlinked.length
                                                        ? 'Choose a competency…'
                                                        : 'No more competencies available'}
                                                </option>
                                                {unlinked.map((choice) => (
                                                    <option key={choice.id} value={choice.id}>
                                                        {choice.label}
                                                    </option>
                                                ))}
                                            </Select>
                                        </Field>
                                        <Field label="On course completion" htmlFor="link-outcome">
                                            <Select id="link-outcome" name="rule_outcome" defaultValue="complete">
                                                {outcomes.map(([value, label]) => (
                                                    <option key={value} value={value}>
                                                        {label}
                                                    </option>
                                                ))}
                                            </Select>
                                        </Field>
                                        <Button type="submit" disabled={processing}>
                                            Link competency
                                        </Button>
                                    </>
                                )}
                            </Form>
                        </CardContent>
                    </Card>

                    {linked.length > 0 ? (
                        <Card className="mb-6">
                            <CardHeader>
                                <CardTitle>Activity evidence</CardTitle>
                                <CardDescription>
                                    Passing a linked assessment or completing a linked lesson rates the competency too.
                                </CardDescription>
                            </CardHeader>
                            <CardContent className="grid gap-4">
                                {activities.length > 0 ? (
                                    <ul className="divide-y rounded-md border">
                                        {activities.map((link) => (
                                            <li
                                                key={link.id}
                                                className="flex flex-wrap items-center gap-2 px-3 py-2 text-sm"
                                            >
                                                <span className="font-medium">{link.activity}</span>
                                                <Badge variant="secondary" className="capitalize">
                                                    {link.kind}
                                                </Badge>
                                                <span className="text-muted-foreground">
                                                    →{' '}
                                                    {
                                                        linked.find(
                                                            (competency) => competency.id === link.competency_id,
                                                        )?.short_name
                                                    }
                                                </span>
                                                <Badge variant="outline">{outcomeLabel[link.rule_outcome]}</Badge>
                                                {link.min_score !== null ? (
                                                    <span className="text-xs text-muted-foreground">
                                                        min {link.min_score}%
                                                    </span>
                                                ) : null}
                                                <Button
                                                    variant="ghost"
                                                    size="icon"
                                                    className="ml-auto"
                                                    aria-label={`Remove ${link.activity} link`}
                                                    onClick={() =>
                                                        router.delete(`${base}/competency-activities/${link.id}`, {
                                                            preserveScroll: true,
                                                        })
                                                    }
                                                >
                                                    <Trash2 className="h-4 w-4" />
                                                </Button>
                                            </li>
                                        ))}
                                    </ul>
                                ) : null}
                                <Form
                                    action={`${base}/competency-activities`}
                                    method="post"
                                    options={{ preserveScroll: true }}
                                    resetOnSuccess
                                    className="grid gap-3 md:grid-cols-5 md:items-end"
                                >
                                    {({ errors, processing }) => (
                                        <>
                                            <Field
                                                label="Competency"
                                                htmlFor="activity-competency"
                                                error={errors.competency_id}
                                            >
                                                <Select id="activity-competency" name="competency_id" required>
                                                    {linked.map((competency) => (
                                                        <option key={competency.id} value={competency.id}>
                                                            {competency.id_number} {competency.short_name}
                                                        </option>
                                                    ))}
                                                </Select>
                                            </Field>
                                            <Field label="Activity type" htmlFor="activity-kind">
                                                <Select
                                                    id="activity-kind"
                                                    value={kind}
                                                    onChange={(event) =>
                                                        setKind(event.target.value as 'assessment' | 'lesson')
                                                    }
                                                >
                                                    <option value="assessment">Assessment</option>
                                                    <option value="lesson">Lesson</option>
                                                </Select>
                                            </Field>
                                            {kind === 'assessment' ? (
                                                <Field
                                                    label="Assessment"
                                                    htmlFor="activity-assessment"
                                                    error={errors.assessment_id}
                                                >
                                                    <Select id="activity-assessment" name="assessment_id" required>
                                                        {assessments.map((choice) => (
                                                            <option key={choice.id} value={choice.id}>
                                                                {choice.label}
                                                            </option>
                                                        ))}
                                                    </Select>
                                                </Field>
                                            ) : (
                                                <Field
                                                    label="Lesson"
                                                    htmlFor="activity-lesson"
                                                    error={errors.lesson_id}
                                                >
                                                    <Select id="activity-lesson" name="lesson_id" required>
                                                        {lessons.map((choice) => (
                                                            <option key={choice.id} value={choice.id}>
                                                                {choice.label}
                                                            </option>
                                                        ))}
                                                    </Select>
                                                </Field>
                                            )}
                                            <Field label="Outcome" htmlFor="activity-outcome">
                                                <Select
                                                    id="activity-outcome"
                                                    name="rule_outcome"
                                                    defaultValue="complete"
                                                >
                                                    {outcomes.map(([value, label]) => (
                                                        <option key={value} value={value}>
                                                            {label}
                                                        </option>
                                                    ))}
                                                </Select>
                                            </Field>
                                            {kind === 'assessment' ? (
                                                <Field
                                                    label="Minimum grade %"
                                                    htmlFor="activity-min"
                                                    error={errors.min_score}
                                                >
                                                    <Input
                                                        id="activity-min"
                                                        name="min_score"
                                                        type="number"
                                                        min={0}
                                                        max={100}
                                                        placeholder="Pass mark"
                                                    />
                                                </Field>
                                            ) : null}
                                            <div className="md:col-span-5">
                                                <Button type="submit" variant="outline" disabled={processing}>
                                                    Link activity
                                                </Button>
                                            </div>
                                        </>
                                    )}
                                </Form>
                            </CardContent>
                        </Card>
                    ) : null}

                    <Card>
                        <CardHeader>
                            <CardTitle>Competency breakdown</CardTitle>
                            <CardDescription>
                                Each learner's rating per competency. Select a cell to rate the learner with an evidence
                                note.
                            </CardDescription>
                        </CardHeader>
                        <CardContent>
                            {linked.length === 0 || breakdown.learners.length === 0 ? (
                                <p className="text-sm text-muted-foreground">
                                    {linked.length === 0
                                        ? 'Link a competency to see the breakdown.'
                                        : 'No learners enrolled yet.'}
                                </p>
                            ) : (
                                <div className="overflow-x-auto">
                                    <Table>
                                        <thead>
                                            <tr>
                                                <Th>Learner</Th>
                                                {linked.map((competency) => (
                                                    <Th key={competency.id} className="text-center">
                                                        <span title={competency.short_name}>
                                                            {competency.id_number}
                                                        </span>
                                                        <div className="text-xs font-normal text-muted-foreground">
                                                            {percent(competency.proficient, breakdown.learners.length)}%
                                                            proficient
                                                        </div>
                                                    </Th>
                                                ))}
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {breakdown.learners.map((learner) => (
                                                <tr key={learner.id}>
                                                    <Td>
                                                        <div className="font-medium">{learner.name}</div>
                                                        <div className="text-xs text-muted-foreground">
                                                            {learner.email}
                                                        </div>
                                                    </Td>
                                                    {linked.map((competency) => {
                                                        const cell = learner.ratings[competency.id];
                                                        return (
                                                            <Td key={competency.id} className="text-center">
                                                                <button
                                                                    type="button"
                                                                    className="rounded px-2 py-1 text-xs hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
                                                                    aria-label={`Rate ${learner.name} on ${competency.short_name}`}
                                                                    onClick={() =>
                                                                        setRating({
                                                                            learner: learner.id,
                                                                            competency: competency.id,
                                                                        })
                                                                    }
                                                                >
                                                                    {cell?.label ? (
                                                                        <Badge
                                                                            variant={
                                                                                cell.proficient ? 'success' : 'warning'
                                                                            }
                                                                        >
                                                                            {cell.label}
                                                                        </Badge>
                                                                    ) : (
                                                                        <span className="text-muted-foreground">
                                                                            Not rated
                                                                        </span>
                                                                    )}
                                                                </button>
                                                            </Td>
                                                        );
                                                    })}
                                                </tr>
                                            ))}
                                        </tbody>
                                    </Table>
                                </div>
                            )}

                            {rating ? (
                                <Form
                                    action={`${base}/competency-ratings`}
                                    method="post"
                                    options={{ preserveScroll: true }}
                                    onSuccess={() => setRating(null)}
                                    className="mt-4 grid gap-3 rounded-md border p-4 md:grid-cols-[10rem_1fr_auto] md:items-end"
                                >
                                    {({ errors, processing }) => (
                                        <>
                                            <input type="hidden" name="user_id" value={rating.learner} />
                                            <input type="hidden" name="competency_id" value={rating.competency} />
                                            <Field label="Rating" htmlFor="rating-value" error={errors.rating}>
                                                <Select id="rating-value" name="rating" required>
                                                    {linked
                                                        .find((competency) => competency.id === rating.competency)
                                                        ?.levels.map((level) => (
                                                            <option key={level.value} value={level.value}>
                                                                {level.name}
                                                                {level.proficient ? ' (proficient)' : ''}
                                                            </option>
                                                        ))}
                                                </Select>
                                            </Field>
                                            <Field label="Evidence note" htmlFor="rating-note" error={errors.note}>
                                                <Textarea id="rating-note" name="note" rows={1} maxLength={2000} />
                                            </Field>
                                            <div className="flex gap-2">
                                                <Button type="submit" disabled={processing}>
                                                    Save rating
                                                </Button>
                                                <Button variant="ghost" onClick={() => setRating(null)}>
                                                    Cancel
                                                </Button>
                                            </div>
                                        </>
                                    )}
                                </Form>
                            ) : null}
                        </CardContent>
                    </Card>
                </>
            )}
        </AppLayout>
    );
}
