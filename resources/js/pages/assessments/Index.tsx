import { Link } from '@inertiajs/react';
import { ClipboardList, Plus } from 'lucide-react';

import { CourseTabs } from '@/components/assessments/course-tabs';
import { assessmentTypeLabels, manageUrl, type Assessment, type CourseRef } from '@/components/assessments/types';
import { Badge } from '@/components/ui/badge';
import { LinkButton } from '@/components/ui/button';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface Row extends Assessment {
    questions: number;
    submissions: number;
    awaiting_grading: number;
}

export default function Index({ course, assessments }: { course: CourseRef; assessments: Row[] }) {
    return (
        <AppLayout title={`Assessments · ${course.title}`}>
            <PageHeader
                eyebrow={course.title}
                title="Assessments"
                description="Quizzes, assignments, and surveys for this course."
                actions={
                    <LinkButton href={manageUrl(course, '/assessments/create')}>
                        <Plus className="h-4 w-4" /> New assessment
                    </LinkButton>
                }
            />
            <CourseTabs course={course} active="assessments" />

            {assessments.length === 0 ? (
                <EmptyState
                    icon={<ClipboardList className="h-8 w-8" />}
                    title="No assessments yet"
                    description="Create a quiz to check understanding, or an assignment for learners to hand in work."
                    action={<LinkButton href={manageUrl(course, '/assessments/create')}>Create assessment</LinkButton>}
                />
            ) : (
                <Table>
                    <thead>
                        <tr>
                            <Th>Title</Th>
                            <Th>Type</Th>
                            <Th className="text-right">Questions</Th>
                            <Th className="text-right">Submissions</Th>
                            <Th>Window</Th>
                        </tr>
                    </thead>
                    <tbody>
                        {assessments.map((assessment) => (
                            <tr key={assessment.id}>
                                <Td>
                                    <Link
                                        href={manageUrl(course, `/assessments/${assessment.id}`)}
                                        className="font-medium text-primary hover:underline"
                                    >
                                        {assessment.title}
                                    </Link>
                                    <div className="mt-1 flex flex-wrap gap-1">
                                        {assessment.required_for_completion ? (
                                            <Badge variant="gold">Required</Badge>
                                        ) : null}
                                        {assessment.awaiting_grading > 0 ? (
                                            <Badge variant="warning">{assessment.awaiting_grading} to grade</Badge>
                                        ) : null}
                                    </div>
                                </Td>
                                <Td>{assessmentTypeLabels[assessment.type]}</Td>
                                <Td className="text-right tabular-nums">{assessment.questions}</Td>
                                <Td className="text-right tabular-nums">{assessment.submissions}</Td>
                                <Td className="text-xs text-muted-foreground">
                                    {assessment.opens_at || assessment.closes_at
                                        ? `${formatDateTime(assessment.opens_at)} → ${formatDateTime(assessment.closes_at)}`
                                        : 'Always open'}
                                </Td>
                            </tr>
                        ))}
                    </tbody>
                </Table>
            )}
        </AppLayout>
    );
}
