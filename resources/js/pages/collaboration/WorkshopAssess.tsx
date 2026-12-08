import { Form, Link } from '@inertiajs/react';
import { ArrowLeft } from 'lucide-react';
import { useState } from 'react';

import type { ActivityRef, CourseRef } from '@/components/collaboration/shell';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, InputError, Textarea } from '@/components/ui/form';
import { useT } from '@/i18n';
import AppLayout from '@/layouts/app-layout';

interface Criterion {
    id: number;
    description: string;
    max_score: number;
    weight: number;
    levels: { score: number; definition: string }[];
}

interface Props {
    course: CourseRef;
    activity: ActivityRef;
    assessment: {
        id: number;
        feedback: string | null;
        scores: Record<string, { score: number | null; comment: string | null }>;
        assessed: boolean;
    };
    submission: { title: string; html: string; author: string };
    strategy: string;
    criteria: Criterion[];
    instructions: string | null;
    editable: boolean;
}

export default function WorkshopAssess({
    course,
    activity,
    assessment,
    submission,
    strategy,
    criteria,
    instructions,
    editable,
}: Props) {
    const t = useT();
    const [scores, setScores] = useState(() => {
        const initial: Record<string, { score: number | null; comment: string }> = {};
        for (const criterion of criteria) {
            const saved = assessment.scores[String(criterion.id)];
            initial[criterion.id] = { score: saved?.score ?? null, comment: saved?.comment ?? '' };
        }
        return initial;
    });
    const set = (id: number, patch: Partial<{ score: number | null; comment: string }>) =>
        setScores((current) => ({ ...current, [id]: { ...current[id], ...patch } }));

    return (
        <AppLayout title={`${t('collaboration.workshop.assess')} — ${activity.title}`}>
            <div className="mb-4">
                <Link
                    href={activity.learner_url}
                    className="inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
                >
                    <ArrowLeft className="h-4 w-4" aria-hidden="true" /> {activity.title}
                </Link>
            </div>
            <h1 className="mb-6 font-serif text-[1.75rem] leading-[1.2] font-semibold">
                {t('collaboration.workshop.assessing', { title: submission.title })}
            </h1>
            <p className="sr-only">{course.title}</p>
            <div className="grid gap-6 lg:grid-cols-2">
                <Card>
                    <CardHeader>
                        <CardTitle className="text-base">{submission.title}</CardTitle>
                        <p className="text-xs text-muted-foreground">{submission.author}</p>
                    </CardHeader>
                    <CardContent>
                        <div
                            className="prose-lesson max-w-none text-sm"
                            dangerouslySetInnerHTML={{ __html: submission.html }}
                        />
                    </CardContent>
                </Card>
                <Form
                    action={`${activity.learner_url}/assessments/${assessment.id}`}
                    method="put"
                    transform={(data) => ({ ...data, scores: JSON.stringify(scores) })}
                    className="grid gap-4"
                >
                    {({ errors, processing }) => (
                        <>
                            {instructions ? (
                                <div
                                    className="prose-lesson max-w-none rounded-md border bg-muted/40 p-3 text-sm"
                                    dangerouslySetInnerHTML={{ __html: instructions }}
                                />
                            ) : null}
                            {criteria.map((criterion, index) => (
                                <fieldset key={criterion.id} className="grid gap-2 rounded-md border p-4">
                                    <legend className="px-1 text-sm font-medium">
                                        {index + 1}. {criterion.description}
                                    </legend>
                                    {strategy === 'rubric' ? (
                                        <div className="grid gap-1">
                                            {criterion.levels.map((level) => (
                                                <label key={level.score} className="flex items-start gap-2 text-sm">
                                                    <input
                                                        type="radio"
                                                        name={`level-${criterion.id}`}
                                                        checked={scores[criterion.id]?.score === level.score}
                                                        onChange={() => set(criterion.id, { score: level.score })}
                                                        disabled={!editable}
                                                    />
                                                    <span>
                                                        <span className="font-medium tabular-nums">{level.score}</span>{' '}
                                                        — {level.definition}
                                                    </span>
                                                </label>
                                            ))}
                                        </div>
                                    ) : strategy === 'accumulative' ? (
                                        <Field
                                            label={t('collaboration.workshop.score_out_of', {
                                                max: criterion.max_score,
                                            })}
                                            htmlFor={`score-${criterion.id}`}
                                        >
                                            <Input
                                                id={`score-${criterion.id}`}
                                                type="number"
                                                min={0}
                                                max={criterion.max_score}
                                                step="0.5"
                                                value={scores[criterion.id]?.score ?? ''}
                                                onChange={(event) =>
                                                    set(criterion.id, {
                                                        score:
                                                            event.target.value === ''
                                                                ? null
                                                                : Number(event.target.value),
                                                    })
                                                }
                                                disabled={!editable}
                                                required
                                            />
                                        </Field>
                                    ) : null}
                                    <Field
                                        label={t('collaboration.workshop.comment')}
                                        htmlFor={`comment-${criterion.id}`}
                                    >
                                        <Textarea
                                            id={`comment-${criterion.id}`}
                                            rows={2}
                                            value={scores[criterion.id]?.comment ?? ''}
                                            onChange={(event) => set(criterion.id, { comment: event.target.value })}
                                            disabled={!editable}
                                        />
                                    </Field>
                                </fieldset>
                            ))}
                            <Field
                                label={t('collaboration.workshop.overall_feedback')}
                                htmlFor="feedback"
                                error={errors.feedback}
                            >
                                <Textarea
                                    id="feedback"
                                    name="feedback"
                                    rows={4}
                                    defaultValue={assessment.feedback ?? ''}
                                    disabled={!editable}
                                />
                            </Field>
                            <InputError message={errors.scores} />
                            {editable ? (
                                <div>
                                    <Button type="submit" disabled={processing}>
                                        {t('collaboration.workshop.save_assessment')}
                                    </Button>
                                </div>
                            ) : (
                                <p className="text-sm text-muted-foreground">
                                    {t('collaboration.workshop.closed_now')}
                                </p>
                            )}
                        </>
                    )}
                </Form>
            </div>
        </AppLayout>
    );
}
