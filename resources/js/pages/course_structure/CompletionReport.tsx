import { Form, router } from '@inertiajs/react';
import { CheckCircle2, Circle, Minus } from 'lucide-react';

import { StructureNav, type StructureCourse } from '@/components/course_structure/structure-nav';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Label, Select } from '@/components/ui/form';
import { EmptyState, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDate } from '@/lib/utils';

interface Props {
    course: StructureCourse;
    columns: { id: number; title: string; kind: string; expected_at: string | null }[];
    rows: {
        user_id: number;
        name: string;
        email: string;
        status: string;
        completed: (boolean | null)[];
        done: number;
    }[];
    groups: { id: number; name: string }[];
    filters: { group: number | null };
    teacher_mark: boolean;
}

export default function CompletionReport({ course, columns, rows, groups, filters, teacher_mark }: Props) {
    const base = `/dashboard/courses/${course.slug}/completion-report`;

    return (
        <AppLayout title={`${course.title} · Activity completion`}>
            <StructureNav course={course} />
            <div className="mb-4 flex flex-wrap items-end justify-between gap-3">
                <div>
                    <h1 className="font-serif text-2xl font-semibold">Activity completion</h1>
                    <p className="text-sm text-muted-foreground">
                        {rows.length} learners × {columns.length} tracked activities
                    </p>
                </div>
                {groups.length ? (
                    <div className="grid gap-1">
                        <Label htmlFor="group-filter">Group</Label>
                        <Select
                            id="group-filter"
                            className="w-56"
                            value={filters.group ?? ''}
                            onChange={(event) =>
                                router.get(base, event.target.value ? { group: event.target.value } : {}, {
                                    preserveScroll: true,
                                })
                            }
                        >
                            <option value="">
                                {course.group_mode === 'separate' ? 'My groups' : 'All participants'}
                            </option>
                            {groups.map((group) => (
                                <option key={group.id} value={group.id}>
                                    {group.name}
                                </option>
                            ))}
                        </Select>
                    </div>
                ) : null}
            </div>

            {rows.length === 0 || columns.length === 0 ? (
                <EmptyState
                    title={columns.length === 0 ? 'No tracked activities' : 'No learners to show'}
                    description="Turn on completion tracking in an activity's settings, or enrol learners."
                />
            ) : (
                <Card>
                    <CardContent className="overflow-x-auto p-0">
                        <Table aria-label="Activity completion">
                            <thead>
                                <tr>
                                    <Th className="sticky left-0 bg-card">Learner</Th>
                                    {columns.map((column) => (
                                        <Th key={column.id} className="min-w-28 align-bottom text-xs" scope="col">
                                            <span className="block">{column.title}</span>
                                            {column.expected_at ? (
                                                <span className="block font-normal text-muted-foreground">
                                                    by {formatDate(column.expected_at)}
                                                </span>
                                            ) : null}
                                        </Th>
                                    ))}
                                    <Th className="text-right">Done</Th>
                                    {teacher_mark ? <Th /> : null}
                                </tr>
                            </thead>
                            <tbody>
                                {rows.map((row) => (
                                    <tr key={row.user_id}>
                                        <Td className="sticky left-0 bg-card">
                                            <span className="block font-medium">{row.name}</span>
                                            <span className="block text-xs text-muted-foreground">{row.email}</span>
                                        </Td>
                                        {row.completed.map((done, index) => (
                                            <Td key={columns[index].id} className="text-center">
                                                {done === true ? (
                                                    <CheckCircle2
                                                        className="mx-auto h-4 w-4 text-emerald-600"
                                                        aria-label={`${columns[index].title}: complete`}
                                                    />
                                                ) : done === false ? (
                                                    <Circle
                                                        className="mx-auto h-4 w-4 text-muted-foreground"
                                                        aria-label={`${columns[index].title}: not complete`}
                                                    />
                                                ) : (
                                                    <Minus
                                                        className="mx-auto h-4 w-4 text-muted-foreground"
                                                        aria-label="n/a"
                                                    />
                                                )}
                                            </Td>
                                        ))}
                                        <Td className="text-right tabular-nums">
                                            {row.done}/{columns.length}
                                        </Td>
                                        {teacher_mark ? (
                                            <Td>
                                                {row.status === 'completed' ? (
                                                    <span className="text-xs text-emerald-700">Course complete</span>
                                                ) : (
                                                    <Form
                                                        action={`/dashboard/courses/${course.slug}/completion-marks`}
                                                        method="post"
                                                        options={{ preserveScroll: true }}
                                                    >
                                                        <input type="hidden" name="user_id" value={row.user_id} />
                                                        <Button type="submit" size="sm" variant="outline">
                                                            Mark complete
                                                        </Button>
                                                    </Form>
                                                )}
                                            </Td>
                                        ) : null}
                                    </tr>
                                ))}
                            </tbody>
                        </Table>
                    </CardContent>
                </Card>
            )}
        </AppLayout>
    );
}
