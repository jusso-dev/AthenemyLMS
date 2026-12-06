import { ArrowLeft, Lock } from 'lucide-react';

import { manageUrl, type CourseRef } from '@/components/assessments/types';
import { Badge } from '@/components/ui/badge';
import { LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

import { HistoryTable, type HistoryEntry } from './GradeHistory';

interface Column {
    id: number;
    title: string;
    passing_score: number;
    category_id: number | null;
    scale: string[] | null;
}
interface Cell {
    score: number | null;
    pending: boolean;
    unreleased: boolean;
    overridden: boolean;
    locked: boolean;
    attempts: number;
    scale_label: string | null;
}
interface Props {
    course: CourseRef;
    learner: { id: number; name: string; email: string };
    columns: Column[];
    categories: { id: number | null; name: string; weight: number }[];
    row: {
        cells: Cell[];
        categories: (number | null)[];
        overall: number | null;
        letter: string | null;
        overall_overridden: boolean;
    } | null;
    history: HistoryEntry[];
}

export default function UserReport({ course, learner, columns, categories, row, history }: Props) {
    return (
        <AppLayout title={`${learner.name} · grades`}>
            <LinkButton variant="ghost" href={manageUrl(course, '/gradebook')} className="mb-4">
                <ArrowLeft className="h-4 w-4" /> Gradebook
            </LinkButton>
            <PageHeader eyebrow={course.title} title={learner.name} description={learner.email} />
            <div className="grid gap-6">
                <Card>
                    <CardHeader>
                        <CardTitle>
                            Course grade: {row?.overall === null || !row ? '—' : `${row.overall}%`}{' '}
                            {row?.letter ? `(${row.letter})` : ''}
                            {row?.overall_overridden ? (
                                <Badge variant="outline" className="ml-2">
                                    Overridden
                                </Badge>
                            ) : null}
                        </CardTitle>
                    </CardHeader>
                    <CardContent>
                        <Table aria-label="Item grades">
                            <thead>
                                <tr>
                                    <Th>Item</Th>
                                    <Th>Category</Th>
                                    <Th className="text-right">Grade</Th>
                                    <Th>Notes</Th>
                                </tr>
                            </thead>
                            <tbody>
                                {columns.map((column, i) => {
                                    const cell = row?.cells[i];
                                    return (
                                        <tr key={column.id}>
                                            <Td>{column.title}</Td>
                                            <Td>
                                                {categories.find((c) => c.id === column.category_id)?.name ??
                                                    'Uncategorised'}
                                            </Td>
                                            <Td className="text-right tabular-nums">
                                                {cell?.scale_label ??
                                                    (cell?.score === null || !cell ? '—' : `${cell.score}%`)}
                                            </Td>
                                            <Td className="text-xs text-muted-foreground">
                                                {[
                                                    cell?.locked ? 'Locked' : null,
                                                    cell?.overridden ? 'Overridden' : null,
                                                    cell?.unreleased
                                                        ? 'Marked, not released'
                                                        : cell?.pending
                                                          ? 'Awaiting marking'
                                                          : null,
                                                ]
                                                    .filter(Boolean)
                                                    .join(' · ')}
                                                {cell?.locked ? (
                                                    <Lock className="ml-1 inline h-3 w-3" aria-hidden="true" />
                                                ) : null}
                                            </Td>
                                        </tr>
                                    );
                                })}
                            </tbody>
                        </Table>
                    </CardContent>
                </Card>
                <section className="grid gap-2">
                    <h2 className="font-serif text-lg font-semibold">Grade history</h2>
                    <HistoryTable history={history} showLearner={false} />
                </section>
            </div>
        </AppLayout>
    );
}
