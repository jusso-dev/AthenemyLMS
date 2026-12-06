import { router } from '@inertiajs/react';
import { Download, Users } from 'lucide-react';

import { CourseTabs } from '@/components/assessments/course-tabs';
import { assessmentTypeLabels, manageUrl, type AssessmentType, type CourseRef } from '@/components/assessments/types';
import { Badge } from '@/components/ui/badge';
import { buttonClass } from '@/components/ui/button';
import { Select } from '@/components/ui/form';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { cn } from '@/lib/utils';

type Weighting = 'equal' | 'points';

interface Column {
    id: number;
    title: string;
    kind: AssessmentType;
    points: number;
    passing_score: number;
    required: boolean;
}

interface Cell {
    score: number | null;
    passed: boolean;
    pending: boolean;
    attempts: number;
}

interface Row {
    user_id: number;
    name: string;
    email: string;
    completion: number;
    cells: Cell[];
    overall: number | null;
}

export default function Gradebook({
    course,
    weighting,
    columns,
    rows,
}: {
    course: CourseRef;
    weighting: Weighting;
    columns: Column[];
    rows: Row[];
}) {
    return (
        <AppLayout title={`Gradebook · ${course.title}`} wide>
            <PageHeader
                eyebrow={course.title}
                title="Gradebook"
                description="Each learner's grade on every graded item. Missing work counts as zero in the course grade."
                actions={
                    <>
                        <label className="flex items-center gap-2 text-sm">
                            <span className="text-muted-foreground">Weight by</span>
                            <Select
                                className="w-40"
                                value={weighting}
                                onChange={(e) =>
                                    router.get(
                                        manageUrl(course, '/gradebook'),
                                        { weighting: e.target.value },
                                        { preserveScroll: true },
                                    )
                                }
                            >
                                <option value="equal">Equal weight</option>
                                <option value="points">Points</option>
                            </Select>
                        </label>
                        <a
                            href={manageUrl(course, `/gradebook/export?weighting=${weighting}`)}
                            className={buttonClass('outline')}
                        >
                            <Download className="h-4 w-4" /> Export CSV
                        </a>
                    </>
                }
            />
            <CourseTabs course={course} active="gradebook" />

            {rows.length === 0 ? (
                <EmptyState
                    icon={<Users className="h-8 w-8" />}
                    title="No learners enrolled"
                    description="Grades appear here once learners enrol."
                />
            ) : (
                <Table>
                    <thead>
                        <tr>
                            <Th className="sticky left-0 z-10 bg-muted">Learner</Th>
                            <Th className="text-right">Lessons</Th>
                            {columns.map((column) => (
                                <Th key={column.id} className="min-w-28 text-right">
                                    <div className="font-medium text-foreground">{column.title}</div>
                                    <div className="text-xs font-normal">
                                        {assessmentTypeLabels[column.kind]}
                                        {column.required ? ' · required' : ''}
                                    </div>
                                </Th>
                            ))}
                            <Th className="text-right">Course grade</Th>
                        </tr>
                    </thead>
                    <tbody>
                        {rows.map((row) => (
                            <tr key={row.user_id}>
                                <Td className="sticky left-0 bg-card">
                                    <div className="font-medium">{row.name}</div>
                                    <div className="text-xs text-muted-foreground">{row.email}</div>
                                </Td>
                                <Td className="text-right tabular-nums">{row.completion}%</Td>
                                {row.cells.map((cell, i) => (
                                    <Td key={columns[i].id} className="text-right">
                                        <GradeCell cell={cell} passingScore={columns[i].passing_score} />
                                    </Td>
                                ))}
                                <Td className="text-right font-semibold tabular-nums">
                                    {row.overall === null ? '—' : `${row.overall}%`}
                                </Td>
                            </tr>
                        ))}
                    </tbody>
                </Table>
            )}
        </AppLayout>
    );
}

function GradeCell({ cell, passingScore }: { cell: Cell; passingScore: number }) {
    if (cell.score === null) {
        return cell.pending ? (
            <Badge variant="warning">To grade</Badge>
        ) : (
            <span className="text-muted-foreground">—</span>
        );
    }
    const passed = cell.score >= passingScore;

    return (
        <span className="inline-flex flex-col items-end">
            <span className={cn('tabular-nums', passed ? 'text-foreground' : 'text-red-700 dark:text-red-300')}>
                {cell.score}%<span className="sr-only">{passed ? ' (passing)' : ' (below pass mark)'}</span>
            </span>
            <span className="text-xs text-muted-foreground">
                {cell.attempts} {cell.attempts === 1 ? 'attempt' : 'attempts'}
                {cell.pending ? ' · 1 to grade' : ''}
            </span>
        </span>
    );
}
