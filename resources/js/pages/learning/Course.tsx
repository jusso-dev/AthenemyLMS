import { Award, CheckCircle2, ClipboardList, PlayCircle } from 'lucide-react';

import { Curriculum, type OutlineSection } from '@/components/learning/curriculum';
import { type Completion, RemainingWork } from '@/components/learning/remaining-work';
import { Badge } from '@/components/ui/badge';
import { LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { EmptyState, PageHeader, Progress } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDate } from '@/lib/utils';

interface AssessmentItem {
    id: number;
    title: string;
    kind: 'quiz' | 'assignment' | 'survey';
    required: boolean;
    passed: boolean;
    closes_at: string | null;
}

interface Props {
    course: { id: number; title: string; slug: string; subtitle: string | null; certificates_enabled: boolean };
    enrollment: { status: 'active' | 'completed'; due_at: string | null; completed_at: string | null };
    sections: OutlineSection[];
    next_lesson: number | null;
    progress: number;
    completion: Completion;
    assessments: AssessmentItem[];
    certificate: string | null;
}

export default function LearnCourse({
    course,
    enrollment,
    sections,
    next_lesson,
    progress,
    completion,
    assessments,
    certificate,
}: Props) {
    const completed = enrollment.status === 'completed';
    const started = completion.completed_lessons > 0;

    return (
        <AppLayout title={course.title}>
            <PageHeader
                eyebrow="Course"
                title={course.title}
                description={course.subtitle ?? undefined}
                actions={
                    next_lesson ? (
                        <LinkButton href={`/learn/${course.slug}/lessons/${next_lesson}`}>
                            <PlayCircle className="h-4 w-4" aria-hidden="true" />
                            {completed ? 'Review lessons' : started ? 'Continue lesson' : 'Start course'}
                        </LinkButton>
                    ) : null
                }
            />

            <Card className="mb-6">
                <CardContent className="flex flex-col gap-4 p-5 sm:flex-row sm:items-center sm:justify-between">
                    <div>
                        <p className="flex items-center gap-2 font-medium">
                            {completed ? (
                                <>
                                    <CheckCircle2 className="h-4 w-4 text-emerald-600" aria-hidden="true" /> Course
                                    complete
                                </>
                            ) : (
                                'Your progress'
                            )}
                        </p>
                        <p className="mt-1 text-sm text-muted-foreground">
                            {completion.completed_lessons} of {completion.total_lessons} lessons complete
                            {enrollment.due_at && !completed ? ` · due ${formatDate(enrollment.due_at)}` : ''}
                            {completed && enrollment.completed_at
                                ? ` · finished ${formatDate(enrollment.completed_at)}`
                                : ''}
                        </p>
                        <p>
                            <RemainingWork completion={completion} />
                        </p>
                    </div>
                    <div className="w-full sm:max-w-xs">
                        <Progress value={progress} label="Course progress" />
                        <p className="mt-1.5 text-right text-xs font-medium text-muted-foreground tabular-nums">
                            {progress}%
                        </p>
                    </div>
                </CardContent>
            </Card>

            {course.certificates_enabled && certificate ? (
                <div className="mb-6 flex flex-col gap-3 rounded-lg border border-gold/50 bg-accent p-5 sm:flex-row sm:items-center sm:justify-between">
                    <div className="flex items-center gap-3">
                        <Award className="h-8 w-8 text-gold" aria-hidden="true" />
                        <div>
                            <p className="font-semibold">Your certificate is ready</p>
                            <p className="font-mono text-xs text-muted-foreground">{certificate}</p>
                        </div>
                    </div>
                    <LinkButton href={`/learn/${course.slug}/certificate`} variant="gold">
                        View certificate
                    </LinkButton>
                </div>
            ) : null}

            <div className="grid gap-6 lg:grid-cols-[1fr_320px]">
                <Card>
                    <CardHeader>
                        <CardTitle>Lessons</CardTitle>
                    </CardHeader>
                    <CardContent>
                        {sections.length === 0 ? (
                            <EmptyState
                                icon={<PlayCircle className="h-8 w-8" />}
                                title="No lessons yet"
                                description="Your instructor hasn't added lessons yet."
                            />
                        ) : (
                            <Curriculum sections={sections} courseSlug={course.slug} mode="learner" />
                        )}
                    </CardContent>
                </Card>

                <div className="flex flex-col gap-6">
                    <Card>
                        <CardHeader>
                            <CardTitle className="flex items-center gap-2">
                                <ClipboardList className="h-4 w-4" aria-hidden="true" /> Assessments
                            </CardTitle>
                        </CardHeader>
                        <CardContent>
                            {assessments.length === 0 ? (
                                <p className="text-sm text-muted-foreground">This course has no assessments.</p>
                            ) : (
                                <ul className="flex flex-col gap-2">
                                    {assessments.map((assessment) => (
                                        <li key={assessment.id} className="rounded-md border p-3 text-sm">
                                            <div className="flex items-start justify-between gap-2">
                                                <span className="font-medium">{assessment.title}</span>
                                                {assessment.passed ? (
                                                    <Badge variant="success">Passed</Badge>
                                                ) : assessment.required ? (
                                                    <Badge variant="warning">Required</Badge>
                                                ) : (
                                                    <Badge variant="secondary">Optional</Badge>
                                                )}
                                            </div>
                                            <p className="mt-1 text-xs text-muted-foreground capitalize">
                                                {assessment.kind}
                                                {assessment.closes_at
                                                    ? ` · closes ${formatDate(assessment.closes_at)}`
                                                    : ''}
                                            </p>
                                            <LinkButton
                                                href={`/learn/${course.slug}/assessments/${assessment.id}`}
                                                variant="link"
                                                size="sm"
                                                className="mt-1 h-auto"
                                                aria-label={`${assessment.passed ? 'Review' : 'Open'} ${assessment.title}`}
                                            >
                                                {assessment.passed ? 'Review' : 'Open'}
                                            </LinkButton>
                                        </li>
                                    ))}
                                </ul>
                            )}
                        </CardContent>
                    </Card>

                    {course.certificates_enabled && !certificate ? (
                        <Card>
                            <CardHeader>
                                <CardTitle className="flex items-center gap-2">
                                    <Award className="h-4 w-4" aria-hidden="true" /> Certificate
                                </CardTitle>
                            </CardHeader>
                            <CardContent>
                                <p className="text-sm text-muted-foreground">
                                    Complete every lesson and required assessment to earn your certificate.
                                </p>
                            </CardContent>
                        </Card>
                    ) : null}
                </div>
            </div>
        </AppLayout>
    );
}
