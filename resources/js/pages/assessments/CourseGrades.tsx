import { Link } from '@inertiajs/react';
import { ArrowLeft } from 'lucide-react';

import { assessmentTypeLabels, learnUrl, type AssessmentType, type CourseRef } from '@/components/assessments/types';
import { Badge } from '@/components/ui/badge';
import { EmptyState, PageHeader, Stat, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

interface Item {
    id: number;
    title: string;
    type: AssessmentType;
    required: boolean;
    passing_score: number;
    attempts: number;
    pending: boolean;
    score: number | null;
    passed: boolean | null;
    released: boolean;
    scale_label: string | null;
    awaiting_release: boolean;
}

export default function CourseGrades({
    course,
    items,
    overall,
    completion,
}: {
    course: CourseRef;
    items: Item[];
    overall: number | null;
    completion: number;
}) {
    return (
        <AppLayout title={`Grades · ${course.title}`}>
            <Link
                href="/dashboard/grades"
                className="mb-4 inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
            >
                <ArrowLeft className="h-4 w-4" /> All grades
            </Link>
            <PageHeader eyebrow="Grades" title={course.title} />

            <div className="mb-6 grid gap-4 sm:grid-cols-2">
                <Stat
                    label="Course grade"
                    value={overall === null ? '—' : `${overall}%`}
                    hint="Equal weight across graded items"
                />
                <Stat label="Lessons complete" value={`${completion}%`} />
            </div>

            {items.length === 0 ? (
                <EmptyState title="Nothing graded in this course" />
            ) : (
                <Table>
                    <thead>
                        <tr>
                            <Th>Item</Th>
                            <Th className="text-right">Attempts</Th>
                            <Th className="text-right">Grade</Th>
                        </tr>
                    </thead>
                    <tbody>
                        {items.map((item) => (
                            <tr key={item.id}>
                                <Td>
                                    <Link
                                        href={learnUrl(course, item.id)}
                                        className="font-medium text-primary hover:underline"
                                    >
                                        {item.title}
                                    </Link>
                                    <div className="mt-1 flex gap-1 text-xs text-muted-foreground">
                                        {assessmentTypeLabels[item.type]} · pass at {item.passing_score}%
                                        {item.required ? <Badge variant="gold">Required</Badge> : null}
                                    </div>
                                </Td>
                                <Td className="text-right tabular-nums">{item.attempts}</Td>
                                <Td className="text-right">
                                    {item.score !== null ? (
                                        <span className="inline-flex items-center gap-2">
                                            <span className="tabular-nums">{item.scale_label ?? `${item.score}%`}</span>
                                            <Badge variant={item.passed ? 'success' : 'destructive'}>
                                                {item.passed ? 'Passed' : 'Not passed'}
                                            </Badge>
                                        </span>
                                    ) : item.awaiting_release ? (
                                        <Badge variant="secondary">Marked, awaiting release</Badge>
                                    ) : item.pending ? (
                                        <Badge variant="warning">Being graded</Badge>
                                    ) : item.attempts > 0 && !item.released ? (
                                        <span className="text-muted-foreground">Not released</span>
                                    ) : (
                                        <span className="text-muted-foreground">—</span>
                                    )}
                                </Td>
                            </tr>
                        ))}
                    </tbody>
                </Table>
            )}
        </AppLayout>
    );
}
