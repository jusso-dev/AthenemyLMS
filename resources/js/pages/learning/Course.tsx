import { Form } from '@inertiajs/react';
import { Award, CheckCircle2, Circle, ClipboardList, PlayCircle } from 'lucide-react';

import { Curriculum, type OutlineSection } from '@/components/learning/curriculum';
import { type Completion, RemainingWork } from '@/components/learning/remaining-work';
import { Badge } from '@/components/ui/badge';
import { Button, LinkButton } from '@/components/ui/button';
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

interface Standing {
    aggregation: 'all' | 'any';
    requirements: { key: string; label: string; met: boolean }[];
    complete: boolean;
    self_completion: boolean;
    self_marked: boolean;
}

interface Props {
    course: {
        id: number;
        title: string;
        slug: string;
        subtitle: string | null;
        certificates_enabled: boolean;
        format: 'topics' | 'weekly' | 'single_activity';
        starts_at: string | null;
    };
    enrollment: { status: 'active' | 'completed'; due_at: string | null; completed_at: string | null };
    sections: OutlineSection[];
    next_lesson: number | null;
    next_activity: { title: string; url: string; kind: string } | null;
    progress: number;
    completion: Completion;
    criteria: Standing | null;
    assessments: AssessmentItem[];
    certificate: string | null;
}

export default function LearnCourse({
    course,
    enrollment,
    sections,
    next_lesson,
    next_activity,
    progress,
    completion,
    criteria,
    assessments,
    certificate,
}: Props) {
    const completed = enrollment.status === 'completed';
    const started = completion.completed_lessons > 0;
    const single =
        course.format === 'single_activity' ? sections.flatMap((section) => section.activities ?? [])[0] : null;
    const primary = single
        ? { href: single.url, label: single.title }
        : next_lesson
          ? {
                href: `/learn/${course.slug}/lessons/${next_lesson}`,
                label: completed ? 'Review lessons' : started ? 'Continue lesson' : 'Start course',
            }
          : next_activity
            ? { href: next_activity.url, label: `Continue: ${next_activity.title}` }
            : null;

    return (
        <AppLayout title={course.title}>
            <PageHeader
                eyebrow="Course"
                title={course.title}
                description={course.subtitle ?? undefined}
                actions={
                    primary ? (
                        <LinkButton href={primary.href}>
                            <PlayCircle className="h-4 w-4" aria-hidden="true" />
                            {primary.label}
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
                        {criteria ? (
                            <CriteriaChecklist criteria={criteria} slug={course.slug} completed={completed} />
                        ) : (
                            <p>
                                <RemainingWork completion={completion} />
                            </p>
                        )}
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
                        <CardTitle>{course.format === 'weekly' ? 'Weeks' : 'Course outline'}</CardTitle>
                    </CardHeader>
                    <CardContent>
                        {sections.length === 0 ? (
                            <EmptyState
                                icon={<PlayCircle className="h-8 w-8" />}
                                title="No lessons yet"
                                description="Your instructor hasn't added lessons yet."
                            />
                        ) : (
                            <Curriculum sections={sections} courseSlug={course.slug} mode="learner" collapsible />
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
                                    {criteria
                                        ? 'Meet the completion requirements above to earn your certificate.'
                                        : 'Complete every lesson and required assessment to earn your certificate.'}
                                </p>
                            </CardContent>
                        </Card>
                    ) : null}
                </div>
            </div>
        </AppLayout>
    );
}

function CriteriaChecklist({ criteria, slug, completed }: { criteria: Standing; slug: string; completed: boolean }) {
    return (
        <div className="mt-2 grid gap-1.5 text-sm">
            <p className="text-muted-foreground">
                To complete this course, meet {criteria.aggregation === 'all' ? 'all' : 'any'} of:
            </p>
            <ul className="grid gap-1" aria-label="Completion requirements">
                {criteria.requirements.map((requirement) => (
                    <li key={requirement.key} className="flex items-center gap-2">
                        {requirement.met ? (
                            <CheckCircle2 className="h-4 w-4 text-emerald-600" aria-hidden="true" />
                        ) : (
                            <Circle className="h-4 w-4 text-muted-foreground" aria-hidden="true" />
                        )}
                        <span>{requirement.label}</span>
                        <span className="sr-only">{requirement.met ? '(done)' : '(not yet)'}</span>
                    </li>
                ))}
            </ul>
            {criteria.self_completion && !criteria.self_marked && !completed ? (
                <Form action={`/learn/${slug}/completion`} method="post" options={{ preserveScroll: true }}>
                    {({ processing }) => (
                        <Button type="submit" size="sm" variant="outline" disabled={processing} className="mt-1">
                            <CheckCircle2 className="h-4 w-4" aria-hidden="true" /> I've completed this course
                        </Button>
                    )}
                </Form>
            ) : null}
        </div>
    );
}
