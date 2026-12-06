import { Link } from '@inertiajs/react';
import { Inbox } from 'lucide-react';

import { Pagination, type Paginator } from '@/components/analytics/pagination';
import { CourseTabs } from '@/components/assessments/course-tabs';
import {
    assessmentTypeLabels,
    manageUrl,
    statusLabels,
    type AssessmentType,
    type CourseRef,
    type SubmissionStatus,
} from '@/components/assessments/types';
import { Badge } from '@/components/ui/badge';
import { LinkButton } from '@/components/ui/button';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface Row {
    id: number;
    learner: { id: number; name: string; email: string };
    assessment: { id: number; title: string; type: AssessmentType };
    attempt_number: number;
    status: SubmissionStatus;
    score: number;
    submitted_at: string;
}

export default function GradingQueue({
    course,
    submissions,
    showing_all,
}: {
    course: CourseRef;
    submissions: Paginator<Row>;
    showing_all: boolean;
}) {
    return (
        <AppLayout title={`Grading · ${course.title}`}>
            <PageHeader
                eyebrow={course.title}
                title="Grading queue"
                description="Essays and assignments waiting for your review, oldest first."
                actions={
                    <LinkButton variant="outline" href={manageUrl(course, showing_all ? '/grading' : '/grading?all=1')}>
                        {showing_all ? 'Show only ungraded' : 'Show all submissions'}
                    </LinkButton>
                }
            />
            <CourseTabs course={course} active="grading" />

            {submissions.data.length === 0 ? (
                <EmptyState
                    icon={<Inbox className="h-8 w-8" />}
                    title="All caught up"
                    description="Nothing is waiting to be graded."
                />
            ) : (
                <Table>
                    <thead>
                        <tr>
                            <Th>Learner</Th>
                            <Th>Assessment</Th>
                            <Th>Submitted</Th>
                            <Th>Status</Th>
                            <Th />
                        </tr>
                    </thead>
                    <tbody>
                        {submissions.data.map((row) => (
                            <tr key={row.id}>
                                <Td>
                                    <div className="font-medium">{row.learner.name}</div>
                                    <div className="text-xs text-muted-foreground">{row.learner.email}</div>
                                </Td>
                                <Td>
                                    <div>{row.assessment.title}</div>
                                    <div className="text-xs text-muted-foreground">
                                        {assessmentTypeLabels[row.assessment.type]} · attempt {row.attempt_number}
                                    </div>
                                </Td>
                                <Td>{formatDateTime(row.submitted_at)}</Td>
                                <Td>
                                    <Badge variant={row.status === 'submitted' ? 'warning' : 'secondary'}>
                                        {statusLabels[row.status]}
                                    </Badge>
                                    {row.status !== 'submitted' ? (
                                        <span className="ml-2 tabular-nums">{row.score}%</span>
                                    ) : null}
                                </Td>
                                <Td className="text-right">
                                    <Link
                                        href={manageUrl(course, `/grading/${row.id}`)}
                                        className="font-medium text-primary hover:underline"
                                    >
                                        {row.status === 'submitted' ? 'Grade' : 'Review'}
                                    </Link>
                                </Td>
                            </tr>
                        ))}
                    </tbody>
                </Table>
            )}
            <Pagination links={submissions.links} label="Submission pages" />
        </AppLayout>
    );
}
