import { Form, Link, router, useForm } from '@inertiajs/react';
import { Download, History, Lock, Pencil, Plus, Trash2, Upload, Users } from 'lucide-react';
import { useState, type FormEvent } from 'react';

import { Pagination, type Paginator } from '@/components/analytics/pagination';

import { CourseTabs } from '@/components/assessments/course-tabs';
import {
    aggregationLabels,
    assessmentTypeLabels,
    manageUrl,
    type Aggregation,
    type AssessmentType,
    type CourseRef,
} from '@/components/assessments/types';
import { Badge } from '@/components/ui/badge';
import { Button, buttonClass } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, InputError, Select } from '@/components/ui/form';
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
    category_id: number | null;
    scale: string[] | null;
    workflow: boolean;
}

interface Category {
    id: number | null;
    name: string;
    weight: number;
    aggregation: Aggregation;
}

interface Letter {
    letter: string;
    min_score: number;
}

interface Cell {
    score: number | null;
    passed: boolean;
    pending: boolean;
    attempts: number;
    unreleased: boolean;
    overridden: boolean;
    locked: boolean;
    scale_label: string | null;
}

interface Row {
    user_id: number;
    name: string;
    email: string;
    completion: number;
    cells: Cell[];
    categories: (number | null)[];
    overall: number | null;
    letter: string | null;
    overall_overridden: boolean;
}

interface Editing {
    userId: number;
    assessmentId: number | null;
    name: string;
    item: string;
    score: number | null;
    locked: boolean;
    scale: string[] | null;
}

export default function Gradebook({
    course,
    weighting,
    columns,
    categories,
    letters,
    defined_categories,
    rows,
    history_count,
    groups = [],
    group_filter = null,
}: {
    course: CourseRef;
    weighting: Weighting;
    columns: Column[];
    categories: Category[];
    letters: Letter[];
    defined_categories: { id: number; name: string; weight: number; aggregation: Aggregation }[];
    rows: Paginator<Row>;
    history_count: number;
    groups?: { id: number; name: string }[];
    group_filter?: number | null;
}) {
    const [editing, setEditing] = useState<Editing | null>(null);

    return (
        <AppLayout title={`Gradebook · ${course.title}`} wide>
            <PageHeader
                eyebrow={course.title}
                title="Gradebook"
                description="Each learner's grade on every graded item. Missing work counts as zero in the course grade."
                actions={
                    <>
                        {groups.length ? (
                            <label className="flex items-center gap-2 text-sm">
                                <span className="text-muted-foreground">Group</span>
                                <Select
                                    className="w-40"
                                    value={group_filter ?? ''}
                                    onChange={(e) =>
                                        router.get(
                                            manageUrl(course, '/gradebook'),
                                            { weighting, ...(e.target.value ? { group: e.target.value } : {}) },
                                            { preserveScroll: true },
                                        )
                                    }
                                >
                                    <option value="">All participants</option>
                                    {groups.map((group) => (
                                        <option key={group.id} value={group.id}>
                                            {group.name}
                                        </option>
                                    ))}
                                </Select>
                            </label>
                        ) : null}
                        <label className="flex items-center gap-2 text-sm">
                            <span className="text-muted-foreground">Weight by</span>
                            <Select
                                className="w-40"
                                value={weighting}
                                onChange={(e) =>
                                    router.get(
                                        manageUrl(course, '/gradebook'),
                                        { weighting: e.target.value, ...(group_filter ? { group: group_filter } : {}) },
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
                        <a
                            href={manageUrl(course, `/gradebook/export.xlsx?weighting=${weighting}`)}
                            className={buttonClass('outline')}
                        >
                            <Download className="h-4 w-4" /> Excel
                        </a>
                        <Link href={manageUrl(course, '/gradebook/history')} className={buttonClass('ghost')}>
                            <History className="h-4 w-4" /> History ({history_count})
                        </Link>
                    </>
                }
            />
            <CourseTabs course={course} active="gradebook" />

            {rows.data.length === 0 ? (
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
                            {categories.map((category) => (
                                <Th key={category.id ?? 'none'} className="min-w-28 text-right">
                                    <div className="font-medium text-foreground">{category.name}</div>
                                    <div className="text-xs font-normal">{category.weight}% of total</div>
                                </Th>
                            ))}
                            <Th className="text-right">Course grade</Th>
                            <Th className="text-right">Letter</Th>
                        </tr>
                    </thead>
                    <tbody>
                        {rows.data.map((row) => (
                            <tr key={row.user_id}>
                                <Td className="sticky left-0 bg-card">
                                    <Link
                                        href={manageUrl(course, `/gradebook/learners/${row.user_id}`)}
                                        className="font-medium hover:underline"
                                    >
                                        {row.name}
                                    </Link>
                                    <div className="text-xs text-muted-foreground">{row.email}</div>
                                </Td>
                                <Td className="text-right tabular-nums">{row.completion}%</Td>
                                {row.cells.map((cell, i) => (
                                    <Td key={columns[i].id} className="group text-right">
                                        <div className="flex items-start justify-end gap-1">
                                            <GradeCell cell={cell} passingScore={columns[i].passing_score} />
                                            <button
                                                type="button"
                                                aria-label={`Edit ${row.name}'s grade for ${columns[i].title}`}
                                                className="rounded p-1 text-muted-foreground opacity-60 group-hover:opacity-100 hover:bg-muted focus-visible:opacity-100 focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
                                                onClick={() =>
                                                    setEditing({
                                                        userId: row.user_id,
                                                        assessmentId: columns[i].id,
                                                        name: row.name,
                                                        item: columns[i].title,
                                                        score: cell.score,
                                                        locked: cell.locked,
                                                        scale: columns[i].scale,
                                                    })
                                                }
                                            >
                                                <Pencil className="h-3.5 w-3.5" />
                                            </button>
                                        </div>
                                    </Td>
                                ))}
                                {row.categories.map((score, i) => (
                                    <Td key={categories[i]?.id ?? 'none'} className="text-right tabular-nums">
                                        {score === null ? '—' : `${score}%`}
                                    </Td>
                                ))}
                                <Td className="text-right font-semibold tabular-nums" data-testid="course-grade">
                                    <button
                                        type="button"
                                        className="rounded px-1 hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
                                        aria-label={`Override ${row.name}'s course grade`}
                                        onClick={() =>
                                            setEditing({
                                                userId: row.user_id,
                                                assessmentId: null,
                                                name: row.name,
                                                item: 'Course grade',
                                                score: row.overall,
                                                locked: false,
                                                scale: null,
                                            })
                                        }
                                    >
                                        {row.overall === null ? '—' : `${row.overall}%`}
                                        {row.overall_overridden ? (
                                            <span className="ml-1 text-xs text-gold">●</span>
                                        ) : null}
                                    </button>
                                </Td>
                                <Td className="text-right font-semibold" data-testid="course-letter">
                                    {row.letter ?? '—'}
                                </Td>
                            </tr>
                        ))}
                    </tbody>
                </Table>
            )}
            <Pagination links={rows.links} label="Learner pages" />

            {editing ? <OverrideDialog course={course} editing={editing} onClose={() => setEditing(null)} /> : null}

            <div className="mt-8 grid gap-6 lg:grid-cols-2">
                <CategoriesCard course={course} categories={defined_categories} />
                <LettersCard course={course} letters={letters} />
                <ImportCard course={course} />
            </div>
        </AppLayout>
    );
}

function GradeCell({ cell, passingScore }: { cell: Cell; passingScore: number }) {
    if (cell.score === null) {
        return cell.unreleased ? (
            <Badge variant="secondary">Not released</Badge>
        ) : cell.pending ? (
            <Badge variant="warning">To grade</Badge>
        ) : (
            <span className="text-muted-foreground">—</span>
        );
    }
    const passed = cell.score >= passingScore;

    return (
        <span className="inline-flex flex-col items-end">
            <span className={cn('tabular-nums', passed ? 'text-foreground' : 'text-destructive')}>
                {cell.locked ? <Lock className="mr-1 inline h-3 w-3" aria-label="Locked" /> : null}
                {cell.scale_label ?? `${cell.score}%`}
                {cell.overridden ? (
                    <span className="ml-1 text-xs text-gold" aria-label="Overridden">
                        ●
                    </span>
                ) : null}
                <span className="sr-only">{passed ? ' (passing)' : ' (below pass mark)'}</span>
            </span>
            <span className="text-xs text-muted-foreground">
                {cell.attempts} {cell.attempts === 1 ? 'attempt' : 'attempts'}
                {cell.pending ? ' · 1 to grade' : ''}
            </span>
        </span>
    );
}

function OverrideDialog({ course, editing, onClose }: { course: CourseRef; editing: Editing; onClose: () => void }) {
    const form = useForm({
        score: editing.score === null ? '' : String(editing.score),
        locked: editing.locked,
    });

    function send(extra: Record<string, unknown>) {
        form.transform((data) => ({
            user_id: editing.userId,
            assessment_id: editing.assessmentId,
            score: data.score === '' ? null : Number(data.score),
            locked: data.locked,
            ...extra,
        }));
        form.post(manageUrl(course, '/grade-overrides'), { preserveScroll: true, onSuccess: onClose });
    }

    return (
        <div
            role="dialog"
            aria-modal="true"
            aria-labelledby="override-title"
            className="fixed inset-0 z-50 grid place-items-center bg-black/40 p-4"
        >
            <Card className="w-full max-w-sm">
                <CardHeader>
                    <CardTitle id="override-title">
                        {editing.name} · {editing.item}
                    </CardTitle>
                </CardHeader>
                <CardContent className="grid gap-3">
                    {editing.scale ? (
                        <Field label="Grade" htmlFor="override-score">
                            <Select
                                id="override-score"
                                value={form.data.score}
                                onChange={(e) => form.setData('score', e.target.value)}
                            >
                                <option value="">—</option>
                                {editing.scale.map((label, i, all) => (
                                    <option key={i} value={Math.round((i * 100) / Math.max(1, all.length - 1))}>
                                        {label}
                                    </option>
                                ))}
                            </Select>
                        </Field>
                    ) : (
                        <Field label="Grade (%)" htmlFor="override-score" error={form.errors.score}>
                            <Input
                                id="override-score"
                                type="number"
                                min={0}
                                max={100}
                                autoFocus
                                value={form.data.score}
                                onChange={(e) => form.setData('score', e.target.value)}
                            />
                        </Field>
                    )}
                    {editing.assessmentId !== null ? (
                        <label className="flex items-center gap-2 text-sm">
                            <input
                                type="checkbox"
                                className="h-4 w-4 accent-[var(--primary)]"
                                checked={form.data.locked}
                                onChange={(e) => form.setData('locked', e.target.checked)}
                            />
                            Lock so regrading can't change it
                        </label>
                    ) : null}
                    <InputError message={(form.errors as Record<string, string | undefined>).user_id} />
                    <div className="flex flex-wrap gap-2">
                        <Button disabled={form.processing} onClick={() => send({})}>
                            Save override
                        </Button>
                        <Button variant="outline" disabled={form.processing} onClick={() => send({ clear: true })}>
                            Clear override
                        </Button>
                        <Button variant="ghost" onClick={onClose}>
                            Cancel
                        </Button>
                    </div>
                </CardContent>
            </Card>
        </div>
    );
}

function ImportCard({ course }: { course: CourseRef }) {
    return (
        <Card>
            <CardHeader>
                <CardTitle>Import grades</CardTitle>
                <p className="text-sm text-muted-foreground">
                    Upload a CSV with an Email column and columns titled like the items above (or "Course grade %").
                    Numbers become overrides; blank cells are left alone.
                </p>
            </CardHeader>
            <CardContent>
                <Form
                    action={manageUrl(course, '/gradebook/import')}
                    method="post"
                    resetOnSuccess
                    options={{ preserveScroll: true }}
                    className="flex flex-wrap items-center gap-2"
                >
                    {({ errors, processing }) => (
                        <>
                            <input
                                type="file"
                                name="file"
                                accept=".csv,.txt"
                                aria-label="Grades CSV"
                                className="max-w-full min-w-0 text-sm file:mr-3 file:rounded-md file:border file:border-input file:bg-card file:px-3 file:py-1.5 file:text-sm"
                            />
                            <Button type="submit" variant="outline" disabled={processing}>
                                <Upload className="h-4 w-4" /> Import
                            </Button>
                            <InputError message={errors.file} className="w-full" />
                        </>
                    )}
                </Form>
            </CardContent>
        </Card>
    );
}

function CategoriesCard({
    course,
    categories,
}: {
    course: CourseRef;
    categories: { id: number; name: string; weight: number; aggregation: Aggregation }[];
}) {
    const used = categories.reduce((sum, category) => sum + category.weight, 0);

    return (
        <Card>
            <CardHeader>
                <CardTitle>Grade categories</CardTitle>
                <p className="text-sm text-muted-foreground">
                    Group items and weight each group in the course total. Assign items to a category in each
                    assessment's settings. {used}% of 100% allocated.
                </p>
            </CardHeader>
            <CardContent className="grid gap-4">
                {categories.length ? (
                    <ul className="grid gap-2">
                        {categories.map((category) => (
                            <li key={category.id}>
                                <Form
                                    action={manageUrl(course, `/grade-categories/${category.id}`)}
                                    method="put"
                                    options={{ preserveScroll: true }}
                                    className="flex flex-wrap items-end gap-2"
                                >
                                    {({ errors, processing }) => (
                                        <>
                                            <Field label="Name" htmlFor={`category-${category.id}-name`}>
                                                <Input
                                                    id={`category-${category.id}-name`}
                                                    name="name"
                                                    defaultValue={category.name}
                                                    required
                                                />
                                            </Field>
                                            <Field label="Weight %" htmlFor={`category-${category.id}-weight`}>
                                                <Input
                                                    id={`category-${category.id}-weight`}
                                                    name="weight"
                                                    type="number"
                                                    min={0}
                                                    max={100}
                                                    className="w-24"
                                                    defaultValue={category.weight}
                                                    required
                                                />
                                            </Field>
                                            <Field label="Aggregation" htmlFor={`category-${category.id}-aggregation`}>
                                                <Select
                                                    id={`category-${category.id}-aggregation`}
                                                    name="aggregation"
                                                    defaultValue={category.aggregation}
                                                    className="w-56"
                                                >
                                                    {Object.entries(aggregationLabels).map(([value, label]) => (
                                                        <option key={value} value={value}>
                                                            {label}
                                                        </option>
                                                    ))}
                                                </Select>
                                            </Field>
                                            <Button type="submit" variant="outline" disabled={processing}>
                                                Save
                                            </Button>
                                            <Button
                                                variant="ghost"
                                                aria-label={`Remove ${category.name}`}
                                                onClick={() =>
                                                    router.delete(
                                                        manageUrl(course, `/grade-categories/${category.id}`),
                                                        {
                                                            preserveScroll: true,
                                                        },
                                                    )
                                                }
                                            >
                                                <Trash2 className="h-4 w-4" />
                                            </Button>
                                            <InputError message={errors.weight ?? errors.name} className="w-full" />
                                        </>
                                    )}
                                </Form>
                            </li>
                        ))}
                    </ul>
                ) : null}
                <Form
                    action={manageUrl(course, '/grade-categories')}
                    method="post"
                    options={{ preserveScroll: true }}
                    resetOnSuccess
                    className="flex flex-wrap items-end gap-2"
                    aria-label="New grade category"
                >
                    {({ errors, processing }) => (
                        <>
                            <Field label="Category name" htmlFor="new-category-name">
                                <Input id="new-category-name" name="name" required />
                            </Field>
                            <Field label="Category weight %" htmlFor="new-category-weight">
                                <Input
                                    id="new-category-weight"
                                    name="weight"
                                    type="number"
                                    min={0}
                                    max={100}
                                    className="w-24"
                                    required
                                />
                            </Field>
                            <Button type="submit" disabled={processing}>
                                <Plus className="h-4 w-4" /> Add category
                            </Button>
                            <InputError message={errors.weight ?? errors.name} className="w-full" />
                        </>
                    )}
                </Form>
            </CardContent>
        </Card>
    );
}

function LettersCard({ course, letters }: { course: CourseRef; letters: Letter[] }) {
    const form = useForm<{ letters: Letter[] }>({ letters });
    const errors = form.errors as Record<string, string | undefined>;

    function update(index: number, patch: Partial<Letter>) {
        form.setData(
            'letters',
            form.data.letters.map((letter, i) => (i === index ? { ...letter, ...patch } : letter)),
        );
    }

    function onSubmit(event: FormEvent) {
        event.preventDefault();
        form.put(manageUrl(course, '/grade-letters'), { preserveScroll: true });
    }

    return (
        <Card>
            <CardHeader>
                <CardTitle>Letter grades</CardTitle>
                <p className="text-sm text-muted-foreground">
                    Scores at or above each boundary earn that letter. The lowest letter starts at 0%.
                </p>
            </CardHeader>
            <CardContent>
                <form onSubmit={onSubmit} className="grid gap-3" aria-label="Letter grade scale">
                    {form.data.letters.map((letter, index) => (
                        <div key={index} className="flex items-end gap-2">
                            <Field label="Letter" htmlFor={`letter-${index}`}>
                                <Input
                                    id={`letter-${index}`}
                                    value={letter.letter}
                                    className="w-24"
                                    onChange={(e) => update(index, { letter: e.target.value })}
                                    required
                                />
                            </Field>
                            <Field label="From %" htmlFor={`letter-${index}-min`}>
                                <Input
                                    id={`letter-${index}-min`}
                                    type="number"
                                    min={0}
                                    max={100}
                                    className="w-24"
                                    value={letter.min_score}
                                    onChange={(e) => update(index, { min_score: Number(e.target.value) })}
                                    required
                                />
                            </Field>
                            <Button
                                variant="ghost"
                                aria-label={`Remove letter ${letter.letter}`}
                                onClick={() =>
                                    form.setData(
                                        'letters',
                                        form.data.letters.filter((_, i) => i !== index),
                                    )
                                }
                            >
                                <Trash2 className="h-4 w-4" />
                            </Button>
                        </div>
                    ))}
                    <InputError message={errors.letters} />
                    <div className="flex flex-wrap gap-2">
                        <Button
                            variant="outline"
                            onClick={() =>
                                form.setData('letters', [...form.data.letters, { letter: '', min_score: 0 }])
                            }
                        >
                            <Plus className="h-4 w-4" /> Add letter
                        </Button>
                        <Button type="submit" disabled={form.processing}>
                            Save letter grades
                        </Button>
                    </div>
                </form>
            </CardContent>
        </Card>
    );
}
