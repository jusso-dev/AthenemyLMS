import { Form, Link } from '@inertiajs/react';
import { CheckCircle2, Circle } from 'lucide-react';

import { ActivityShell, type ActivityRef, type CourseRef, type Frame } from '@/components/collaboration/shell';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, Textarea } from '@/components/ui/form';
import { useT } from '@/i18n';

interface Props {
    course: CourseRef;
    activity: ActivityRef;
    phase: { key: string; label: string };
    strategy: string;
    instructions: { submission: string | null; assessment: string | null };
    submission: { id: number; title: string; body: string; html: string } | null;
    to_review: { id: number; author: string; title: string; assessed: boolean; grade: number | null }[];
    received: { reviewer: string; grade: number | null; feedback: string | null }[];
    grades: { submission: number | null; assessment: number | null; feedback: string | null } | null;
    examples: { id: number; title: string; html: string }[];
    criteria: { id: number; description: string; max_score: number }[];
    can_submit: boolean;
    frame: Frame;
}

const PHASES = ['setup', 'submission', 'assessment', 'evaluation', 'closed'];

function grade(value: number | null) {
    return value === null ? '—' : `${Math.round(value * 10) / 10}%`;
}

export default function Workshop(props: Props) {
    const t = useT();
    const { course, activity, phase, submission, to_review, received, grades, examples, can_submit, frame } = props;
    const current = PHASES.indexOf(phase.key);

    return (
        <ActivityShell
            course={course}
            activity={activity}
            frame={frame}
            actions={<Badge variant="gold">{t(`collaboration.workshop.phases.${phase.key}`)}</Badge>}
        >
            <ol className="mb-6 flex flex-wrap gap-2" aria-label={t('collaboration.workshop.phases_label')}>
                {PHASES.map((key, index) => (
                    <li
                        key={key}
                        aria-current={index === current ? 'step' : undefined}
                        className={`flex items-center gap-1.5 rounded-full border px-3 py-1 text-xs ${
                            index === current ? 'border-gold bg-accent font-semibold' : 'text-muted-foreground'
                        }`}
                    >
                        {index < current ? (
                            <CheckCircle2 className="h-3.5 w-3.5" aria-hidden="true" />
                        ) : (
                            <Circle className="h-3.5 w-3.5" aria-hidden="true" />
                        )}
                        {t(`collaboration.workshop.phases.${key}`)}
                    </li>
                ))}
            </ol>

            <div className="grid gap-6">
                {grades ? (
                    <Card role="region" aria-label={t('collaboration.workshop.your_grades')}>
                        <CardHeader>
                            <CardTitle className="text-base">{t('collaboration.workshop.your_grades')}</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-3 sm:grid-cols-2">
                            <div>
                                <div className="text-sm text-muted-foreground">
                                    {t('collaboration.workshop.submission_grade')}
                                </div>
                                <div className="text-2xl font-semibold tabular-nums">{grade(grades.submission)}</div>
                            </div>
                            <div>
                                <div className="text-sm text-muted-foreground">
                                    {t('collaboration.workshop.assessment_grade')}
                                </div>
                                <div className="text-2xl font-semibold tabular-nums">{grade(grades.assessment)}</div>
                            </div>
                            {grades.feedback ? (
                                <p className="text-sm sm:col-span-2">
                                    <span className="font-medium">{t('collaboration.workshop.teacher_feedback')}</span>{' '}
                                    {grades.feedback}
                                </p>
                            ) : null}
                        </CardContent>
                    </Card>
                ) : null}

                <Card>
                    <CardHeader>
                        <CardTitle className="text-base">{t('collaboration.workshop.your_submission')}</CardTitle>
                    </CardHeader>
                    <CardContent className="grid gap-4">
                        {props.instructions.submission ? (
                            <div
                                className="prose-lesson max-w-none text-sm"
                                dangerouslySetInnerHTML={{ __html: props.instructions.submission }}
                            />
                        ) : null}
                        {can_submit ? (
                            <Form action={`${activity.learner_url}/submission`} method="post" className="grid gap-3">
                                {({ errors, processing }) => (
                                    <>
                                        <Field
                                            label={t('collaboration.workshop.submission_title')}
                                            htmlFor="submission-title"
                                            error={errors.title}
                                        >
                                            <Input
                                                id="submission-title"
                                                name="title"
                                                defaultValue={submission?.title ?? ''}
                                                required
                                            />
                                        </Field>
                                        <Field
                                            label={t('collaboration.workshop.submission_body')}
                                            htmlFor="submission-body"
                                            error={errors.body}
                                            hint={t('collaboration.markdown_hint')}
                                        >
                                            <Textarea
                                                id="submission-body"
                                                name="body"
                                                rows={8}
                                                defaultValue={submission?.body ?? ''}
                                                required
                                            />
                                        </Field>
                                        <div>
                                            <Button type="submit" disabled={processing}>
                                                {submission
                                                    ? t('collaboration.workshop.update_submission')
                                                    : t('collaboration.workshop.save_submission')}
                                            </Button>
                                        </div>
                                    </>
                                )}
                            </Form>
                        ) : submission ? (
                            <div>
                                <h3 className="mb-2 font-medium">{submission.title}</h3>
                                <div
                                    className="prose-lesson max-w-none text-sm"
                                    dangerouslySetInnerHTML={{ __html: submission.html }}
                                />
                            </div>
                        ) : (
                            <p className="text-sm text-muted-foreground">
                                {phase.key === 'setup'
                                    ? t('collaboration.workshop.not_open')
                                    : t('collaboration.workshop.no_submission')}
                            </p>
                        )}
                    </CardContent>
                </Card>

                {examples.length > 0 ? (
                    <Card>
                        <CardHeader>
                            <CardTitle className="text-base">{t('collaboration.workshop.examples')}</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-4">
                            {examples.map((example) => (
                                <details key={example.id} className="rounded-md border p-3">
                                    <summary className="cursor-pointer font-medium">{example.title}</summary>
                                    <div
                                        className="prose-lesson mt-2 max-w-none text-sm"
                                        dangerouslySetInnerHTML={{ __html: example.html }}
                                    />
                                </details>
                            ))}
                        </CardContent>
                    </Card>
                ) : null}

                <Card>
                    <CardHeader>
                        <CardTitle className="text-base">{t('collaboration.workshop.to_review')}</CardTitle>
                    </CardHeader>
                    <CardContent>
                        {to_review.length === 0 ? (
                            <p className="text-sm text-muted-foreground">
                                {t('collaboration.workshop.none_allocated')}
                            </p>
                        ) : (
                            <ul className="grid gap-2">
                                {to_review.map((review) => (
                                    <li
                                        key={review.id}
                                        className="flex flex-wrap items-center justify-between gap-2 rounded-md border p-3"
                                    >
                                        <div>
                                            <div className="font-medium">{review.title}</div>
                                            <div className="text-xs text-muted-foreground">{review.author}</div>
                                        </div>
                                        <div className="flex items-center gap-2">
                                            {review.assessed ? (
                                                <Badge variant="success">{t('collaboration.workshop.assessed')}</Badge>
                                            ) : (
                                                <Badge variant="warning">{t('collaboration.workshop.to_do')}</Badge>
                                            )}
                                            <Link
                                                href={`${activity.learner_url}/assessments/${review.id}`}
                                                className="text-sm font-medium text-primary underline-offset-4 hover:underline"
                                            >
                                                {phase.key === 'assessment'
                                                    ? t('collaboration.workshop.assess')
                                                    : t('collaboration.workshop.view')}
                                                <span className="sr-only"> {review.title}</span>
                                            </Link>
                                        </div>
                                    </li>
                                ))}
                            </ul>
                        )}
                    </CardContent>
                </Card>

                {received.length > 0 ? (
                    <Card>
                        <CardHeader>
                            <CardTitle className="text-base">{t('collaboration.workshop.received')}</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-3">
                            {received.map((review, index) => (
                                <div key={index} className="rounded-md border p-3 text-sm">
                                    <div className="flex justify-between gap-2 font-medium">
                                        <span>{review.reviewer}</span>
                                        <span className="tabular-nums">{grade(review.grade)}</span>
                                    </div>
                                    {review.feedback ? (
                                        <p className="mt-1 whitespace-pre-line">{review.feedback}</p>
                                    ) : null}
                                </div>
                            ))}
                        </CardContent>
                    </Card>
                ) : null}
            </div>
        </ActivityShell>
    );
}
