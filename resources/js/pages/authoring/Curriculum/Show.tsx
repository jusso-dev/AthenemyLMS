import { Form, Link, router, usePage } from '@inertiajs/react';
import {
    ArrowDown,
    ArrowUp,
    CheckCircle2,
    ChevronsDown,
    ChevronsUp,
    EyeOff,
    GripVertical,
    Lock,
    Pencil,
    Plus,
    Settings2,
    Trash2,
} from 'lucide-react';
import { useCallback, useEffect, useState, type DragEvent } from 'react';

import { CourseNav } from '@/components/authoring/course-nav';
import { ReadinessPanel } from '@/components/authoring/readiness-panel';
import type { Course, Readiness } from '@/components/authoring/types';
import { ActivityChooser, type ChooserEntry } from '@/components/course_structure/activity-chooser';
import { ActivityIcon } from '@/components/course_structure/activity-icon';
import {
    emptyRestriction,
    RestrictionBuilder,
    serializeRestriction,
    type ModuleOption,
    type NamedOption,
    type Restriction,
} from '@/components/course_structure/restriction-builder';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input, InputError, Textarea } from '@/components/ui/form';
import { EmptyState } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { cn, formatDate } from '@/lib/utils';
import type { SharedProps } from '@/types';

interface LessonOutline {
    id: number;
    title: string;
    slug: string;
    duration_minutes: number;
    preview: boolean;
    visible: boolean;
    has_content: boolean;
    has_video: boolean;
    resources: number;
    available_from: string | null;
}

interface ActivityOutline {
    id: number;
    kind: string;
    kind_label: string;
    icon: string;
    ref_id: number | null;
    title: string;
    detail: string | null;
    visible: boolean;
    hidden_by_source: boolean;
    indent: number;
    completion: string | null;
    restricted: boolean;
    available_from: string | null;
    teacher_url: string | null;
    settings_url: string;
    removable: boolean;
    lesson: LessonOutline | null;
}

interface SectionOutline {
    id: number;
    title: string;
    summary: string | null;
    visible: boolean;
    restrictions: Restriction | null;
    lessons: LessonOutline[];
    activities: ActivityOutline[];
}

interface Props {
    course: Course;
    sections: SectionOutline[];
    readiness: Readiness;
    chooser: ChooserEntry[];
    modules: ModuleOption[];
    groups: NamedOption[];
    groupings: NamedOption[];
}

type DragItem = { kind: 'section'; id: number } | { kind: 'activity'; id: number };

function moveSection(sections: SectionOutline[], from: number, to: number) {
    if (to < 0 || to >= sections.length) return sections;
    const next = [...sections];
    const [moved] = next.splice(from, 1);
    next.splice(to, 0, moved);
    return next;
}

/** Moves an activity up/down within its section, crossing into the neighbouring section at the edges. */
function stepActivity(sections: SectionOutline[], activityId: number, direction: -1 | 1) {
    const next = sections.map((section) => ({ ...section, activities: [...section.activities] }));
    const sectionIndex = next.findIndex((section) => section.activities.some((item) => item.id === activityId));
    if (sectionIndex === -1) return sections;
    const items = next[sectionIndex].activities;
    const index = items.findIndex((item) => item.id === activityId);
    const target = index + direction;

    if (target >= 0 && target < items.length) {
        const [moved] = items.splice(index, 1);
        items.splice(target, 0, moved);
        return next;
    }

    const neighbour = next[sectionIndex + direction];
    if (!neighbour) return sections;
    const [moved] = items.splice(index, 1);
    if (direction === -1) neighbour.activities.push(moved);
    else neighbour.activities.unshift(moved);
    return next;
}

function placeActivity(sections: SectionOutline[], activityId: number, sectionId: number, beforeId: number | null) {
    const moved = sections.flatMap((section) => section.activities).find((item) => item.id === activityId);
    const next = sections.map((section) => ({
        ...section,
        activities: section.activities.filter((item) => item.id !== activityId),
    }));
    const target = next.find((section) => section.id === sectionId);
    if (!moved || !target) return sections;
    const index = beforeId === null ? -1 : target.activities.findIndex((item) => item.id === beforeId);
    if (index === -1) target.activities.push(moved);
    else target.activities.splice(index, 0, moved);
    return next;
}

function moveToSection(sections: SectionOutline[], activityId: number, sectionId: number) {
    return placeActivity(sections, activityId, sectionId, null);
}

export default function Curriculum({
    course,
    sections: initial,
    readiness,
    chooser,
    modules,
    groups,
    groupings,
}: Props) {
    const { errors } = usePage<SharedProps>().props;
    const [sections, setSections] = useState(initial);
    const [dirty, setDirty] = useState(false);
    const [dragging, setDragging] = useState<DragItem | null>(null);
    const [announcement, setAnnouncement] = useState('');
    const [editingSection, setEditingSection] = useState<number | null>(null);
    const [restricting, setRestricting] = useState<number | null>(null);
    const [choosingFor, setChoosingFor] = useState<SectionOutline | null>(null);
    const base = `/dashboard/courses/${course.slug}`;
    const closeChooser = useCallback(() => setChoosingFor(null), []);

    useEffect(() => {
        setSections(initial);
        setDirty(false);
    }, [initial]);

    const update = (next: SectionOutline[], message: string) => {
        if (next === sections) return;
        setSections(next);
        setDirty(true);
        setAnnouncement(message);
    };

    const saveOrder = () => {
        router.put(
            `${base}/curriculum`,
            {
                sections: sections.map((section) => ({
                    id: section.id,
                    activities: section.activities.map((item) => item.id),
                })),
            },
            { preserveScroll: true },
        );
    };

    const dropOnSection = (event: DragEvent, sectionId: number, beforeId: number | null) => {
        event.preventDefault();
        event.stopPropagation();
        if (!dragging) return;
        if (dragging.kind === 'activity') {
            update(placeActivity(sections, dragging.id, sectionId, beforeId), 'Activity moved.');
        } else {
            const from = sections.findIndex((section) => section.id === dragging.id);
            const to = sections.findIndex((section) => section.id === sectionId);
            update(moveSection(sections, from, to), 'Section moved.');
        }
        setDragging(null);
    };

    const totalActivities = sections.reduce((sum, section) => sum + section.activities.length, 0);
    const totalMinutes = sections.reduce(
        (sum, section) => sum + section.lessons.reduce((acc, lesson) => acc + lesson.duration_minutes, 0),
        0,
    );

    return (
        <AppLayout title={`${course.title} · Curriculum`}>
            <CourseNav course={course} />
            <p className="sr-only" aria-live="polite">
                {announcement}
            </p>

            <div className="grid gap-6 lg:grid-cols-[1fr_20rem]">
                <div className="grid content-start gap-4">
                    <div className="flex flex-wrap items-center justify-between gap-3">
                        <p className="text-sm text-muted-foreground">
                            {sections.length} sections · {totalActivities} activities · {totalMinutes} min. Drag items,
                            or use the arrow buttons, then save the order.
                        </p>
                        {dirty ? (
                            <div className="flex gap-2">
                                <Button variant="ghost" size="sm" onClick={() => update(initial, 'Changes discarded.')}>
                                    Discard
                                </Button>
                                <Button size="sm" variant="gold" onClick={saveOrder}>
                                    Save order
                                </Button>
                            </div>
                        ) : null}
                    </div>
                    <InputError message={errors.sections} />

                    {sections.length === 0 ? (
                        <EmptyState
                            title="No sections yet"
                            description="Add a section to start building the outline."
                        />
                    ) : null}

                    {sections.map((section, sectionIndex) => (
                        <Card
                            key={section.id}
                            onDragOver={(event) => event.preventDefault()}
                            onDrop={(event) => dropOnSection(event, section.id, null)}
                            className={dragging ? 'ring-1 ring-gold/30' : undefined}
                            aria-label={`Section ${section.title}`}
                            role="region"
                        >
                            <CardHeader className="flex-row flex-wrap items-start gap-2 pb-3">
                                <span
                                    draggable
                                    onDragStart={() => setDragging({ kind: 'section', id: section.id })}
                                    onDragEnd={() => setDragging(null)}
                                    className="mt-1 cursor-grab text-muted-foreground"
                                    aria-hidden="true"
                                >
                                    <GripVertical className="h-4 w-4" />
                                </span>
                                <div className="min-w-0 flex-1">
                                    {editingSection === section.id ? (
                                        <SectionForm
                                            base={base}
                                            section={section}
                                            onDone={() => setEditingSection(null)}
                                        />
                                    ) : (
                                        <>
                                            <CardTitle className="flex flex-wrap items-center gap-x-2 gap-y-1 text-base">
                                                <span className="text-muted-foreground tabular-nums">
                                                    {sectionIndex + 1}.
                                                </span>{' '}
                                                {section.title}
                                                {!section.visible ? (
                                                    <Badge variant="secondary">
                                                        <EyeOff className="mr-1 h-3 w-3" aria-hidden="true" /> Hidden
                                                    </Badge>
                                                ) : null}
                                                {section.restrictions ? (
                                                    <Badge variant="outline">
                                                        <Lock className="mr-1 h-3 w-3" aria-hidden="true" /> Restricted
                                                    </Badge>
                                                ) : null}
                                            </CardTitle>
                                            {section.summary ? (
                                                <p className="mt-1 text-sm text-muted-foreground">{section.summary}</p>
                                            ) : null}
                                        </>
                                    )}
                                </div>
                                {editingSection === section.id ? null : (
                                    <div className="-ml-1 flex w-full shrink-0 gap-1 pl-6 sm:ml-0 sm:w-auto sm:pl-0">
                                        <Button
                                            size="icon"
                                            variant="ghost"
                                            className="h-8 w-8"
                                            aria-label={`Move section ${section.title} up`}
                                            disabled={sectionIndex === 0}
                                            onClick={() =>
                                                update(
                                                    moveSection(sections, sectionIndex, sectionIndex - 1),
                                                    `${section.title} moved up.`,
                                                )
                                            }
                                        >
                                            <ChevronsUp className="h-4 w-4" />
                                        </Button>
                                        <Button
                                            size="icon"
                                            variant="ghost"
                                            className="h-8 w-8"
                                            aria-label={`Move section ${section.title} down`}
                                            disabled={sectionIndex === sections.length - 1}
                                            onClick={() =>
                                                update(
                                                    moveSection(sections, sectionIndex, sectionIndex + 1),
                                                    `${section.title} moved down.`,
                                                )
                                            }
                                        >
                                            <ChevronsDown className="h-4 w-4" />
                                        </Button>
                                        <Button
                                            size="icon"
                                            variant="ghost"
                                            className="h-8 w-8"
                                            aria-label={`Restrict access to section ${section.title}`}
                                            aria-expanded={restricting === section.id}
                                            onClick={() =>
                                                setRestricting(restricting === section.id ? null : section.id)
                                            }
                                        >
                                            <Lock className="h-4 w-4" />
                                        </Button>
                                        <Button
                                            size="icon"
                                            variant="ghost"
                                            className="h-8 w-8"
                                            aria-label={`Edit section ${section.title}`}
                                            onClick={() => setEditingSection(section.id)}
                                        >
                                            <Pencil className="h-4 w-4" />
                                        </Button>
                                        <Button
                                            size="icon"
                                            variant="ghost"
                                            className="h-8 w-8 text-destructive"
                                            aria-label={`Delete section ${section.title}`}
                                            onClick={() => {
                                                if (
                                                    confirm(
                                                        `Delete “${section.title}” and its ${section.lessons.length} lessons?`,
                                                    )
                                                ) {
                                                    router.delete(`${base}/sections/${section.id}`, {
                                                        preserveScroll: true,
                                                    });
                                                }
                                            }}
                                        >
                                            <Trash2 className="h-4 w-4" />
                                        </Button>
                                    </div>
                                )}
                            </CardHeader>
                            <CardContent className="grid gap-2">
                                {restricting === section.id ? (
                                    <SectionRestrictions
                                        base={base}
                                        section={section}
                                        options={{ modules, groups, groupings }}
                                        onDone={() => setRestricting(null)}
                                    />
                                ) : null}

                                {section.activities.length === 0 ? (
                                    <p className="rounded-md border border-dashed px-3 py-4 text-center text-sm text-muted-foreground">
                                        No activities yet. Drop one here or add one below.
                                    </p>
                                ) : (
                                    <ol className="grid gap-1.5" aria-label={`Activities in ${section.title}`}>
                                        {section.activities.map((item, itemIndex) => (
                                            <ActivityRow
                                                key={item.id}
                                                item={item}
                                                first={sectionIndex === 0 && itemIndex === 0}
                                                last={
                                                    sectionIndex === sections.length - 1 &&
                                                    itemIndex === section.activities.length - 1
                                                }
                                                sections={sections}
                                                sectionId={section.id}
                                                onStep={(direction) =>
                                                    update(
                                                        stepActivity(sections, item.id, direction),
                                                        `${item.title} moved ${direction === -1 ? 'up' : 'down'}.`,
                                                    )
                                                }
                                                onMove={(targetId) =>
                                                    update(
                                                        moveToSection(sections, item.id, targetId),
                                                        `${item.title} moved to ${sections.find((s) => s.id === targetId)?.title}.`,
                                                    )
                                                }
                                                onDragStart={() => setDragging({ kind: 'activity', id: item.id })}
                                                onDragEnd={() => setDragging(null)}
                                                onDrop={(event) => dropOnSection(event, section.id, item.id)}
                                                onRemove={() => {
                                                    if (confirm(`Remove “${item.title}” from the course?`)) {
                                                        router.delete(`${base}/activities/${item.id}`, {
                                                            preserveScroll: true,
                                                        });
                                                    }
                                                }}
                                            />
                                        ))}
                                    </ol>
                                )}

                                <Form
                                    action={`${base}/lessons`}
                                    method="post"
                                    className="mt-1 flex gap-2"
                                    options={{ preserveScroll: true }}
                                    errorBag={`lesson-${section.id}`}
                                >
                                    {({ errors, processing }) => (
                                        <div className="grid flex-1 gap-1">
                                            <div className="flex flex-wrap gap-2">
                                                <input type="hidden" name="_form" value={`lesson-${section.id}`} />
                                                <input type="hidden" name="section_id" value={section.id} />
                                                <Input
                                                    name="title"
                                                    placeholder="New lesson title"
                                                    aria-label={`New lesson in ${section.title}`}
                                                    required
                                                    disabled={dirty}
                                                    className="min-w-40 flex-1"
                                                />
                                                <Button
                                                    type="submit"
                                                    size="default"
                                                    variant="outline"
                                                    disabled={processing || dirty}
                                                >
                                                    <Plus className="h-4 w-4" aria-hidden="true" /> Lesson
                                                </Button>
                                                <Button
                                                    variant="gold"
                                                    disabled={dirty}
                                                    onClick={() => setChoosingFor(section)}
                                                    aria-label={`Add an activity to ${section.title}`}
                                                >
                                                    <Plus className="h-4 w-4" aria-hidden="true" /> Add an activity
                                                </Button>
                                            </div>
                                            <InputError message={errors.title ?? errors.section_id} />
                                        </div>
                                    )}
                                </Form>
                            </CardContent>
                        </Card>
                    ))}

                    <Card>
                        <CardHeader>
                            <CardTitle className="text-base">Add section</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <Form
                                action={`${base}/sections`}
                                method="post"
                                className="grid gap-3"
                                resetOnSuccess
                                options={{ preserveScroll: true }}
                            >
                                {({ errors, processing }) => (
                                    <>
                                        <Field label="Title" htmlFor="new-section-title" error={errors.title}>
                                            <Input
                                                id="new-section-title"
                                                name="title"
                                                placeholder={
                                                    course.format === 'weekly'
                                                        ? 'e.g. Week 1 — Foundations'
                                                        : 'e.g. Getting started'
                                                }
                                                required
                                                disabled={dirty}
                                            />
                                        </Field>
                                        <Field label="Summary" htmlFor="new-section-summary" error={errors.summary}>
                                            <Textarea
                                                id="new-section-summary"
                                                name="summary"
                                                rows={2}
                                                disabled={dirty}
                                            />
                                        </Field>
                                        <input type="hidden" name="visible" value="1" />
                                        <div>
                                            <Button type="submit" disabled={processing || dirty}>
                                                <Plus className="h-4 w-4" aria-hidden="true" /> Add section
                                            </Button>
                                            {dirty ? (
                                                <p className="mt-2 text-xs text-muted-foreground">
                                                    Save or discard the new order first.
                                                </p>
                                            ) : null}
                                        </div>
                                    </>
                                )}
                            </Form>
                        </CardContent>
                    </Card>
                </div>

                <aside className="grid content-start gap-4">
                    <Card>
                        <CardHeader>
                            <CardTitle className="text-base">Publish readiness</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <ReadinessPanel readiness={readiness} compact />
                        </CardContent>
                    </Card>
                    <Card>
                        <CardHeader>
                            <CardTitle className="text-base">Completion & access</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-2 text-sm">
                            <p className="text-muted-foreground">
                                Each activity's settings decide how it completes and who can open it.
                            </p>
                            <Link href={`${base}/completion`} className="text-primary hover:underline">
                                Course completion criteria
                            </Link>
                            <Link href={`${base}/completion-report`} className="text-primary hover:underline">
                                Activity completion report
                            </Link>
                            <Link href={`${base}/groups`} className="text-primary hover:underline">
                                Groups & groupings
                            </Link>
                        </CardContent>
                    </Card>
                </aside>
            </div>

            {choosingFor ? (
                <ActivityChooser
                    open
                    onClose={closeChooser}
                    entries={chooser}
                    base={base}
                    section={{ id: choosingFor.id, title: choosingFor.title }}
                />
            ) : null}
        </AppLayout>
    );
}

function ActivityRow({
    item,
    first,
    last,
    sections,
    sectionId,
    onStep,
    onMove,
    onDragStart,
    onDragEnd,
    onDrop,
    onRemove,
}: {
    item: ActivityOutline;
    first: boolean;
    last: boolean;
    sections: SectionOutline[];
    sectionId: number;
    onStep: (direction: -1 | 1) => void;
    onMove: (sectionId: number) => void;
    onDragStart: () => void;
    onDragEnd: () => void;
    onDrop: (event: DragEvent) => void;
    onRemove: () => void;
}) {
    const lesson = item.lesson;
    const hidden = !item.visible || item.hidden_by_source;
    const href = item.teacher_url ?? item.settings_url;

    return (
        <li
            draggable
            onDragStart={(event) => {
                event.stopPropagation();
                onDragStart();
            }}
            onDragEnd={onDragEnd}
            onDragOver={(event) => event.preventDefault()}
            onDrop={onDrop}
            className={cn(
                'flex flex-wrap items-center gap-x-2 gap-y-1 rounded-md border bg-background px-2 py-2 sm:flex-nowrap',
                hidden && 'opacity-70',
            )}
            style={{ marginLeft: `min(${item.indent * 1.25}rem, 15%)` }}
            data-activity-kind={item.kind}
        >
            <GripVertical className="h-4 w-4 shrink-0 cursor-grab text-muted-foreground" aria-hidden="true" />
            <span className="rounded bg-primary/10 p-1.5 text-primary" title={item.kind_label}>
                <ActivityIcon name={item.icon} className="h-3.5 w-3.5" />
            </span>
            <div className="min-w-0 flex-1 basis-[calc(100%-4.5rem)] sm:basis-auto">
                <Link href={href} className="block text-sm font-medium break-words hover:underline sm:truncate">
                    {item.title}
                </Link>
                <div className="mt-0.5 flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
                    <span>{item.kind_label}</span>
                    {item.detail ? <span>{item.detail}</span> : null}
                    {lesson && !lesson.has_content && !lesson.has_video ? <Badge variant="warning">Empty</Badge> : null}
                    {lesson?.preview ? <Badge variant="outline">Preview</Badge> : null}
                    {hidden ? <Badge variant="secondary">Hidden</Badge> : null}
                    {item.restricted ? (
                        <span className="inline-flex items-center gap-1">
                            <Lock className="h-3 w-3" aria-hidden="true" /> Restricted
                        </span>
                    ) : null}
                    {item.completion ? (
                        <span className="inline-flex items-center gap-1">
                            <CheckCircle2 className="h-3 w-3" aria-hidden="true" /> {item.completion}
                        </span>
                    ) : null}
                    {lesson?.available_from ? <span>Opens {formatDate(lesson.available_from)}</span> : null}
                </div>
            </div>
            {sections.length > 1 ? (
                <label className="hidden sm:block">
                    <span className="sr-only">Move {item.title} to section</span>
                    <select
                        className="h-8 max-w-36 rounded-md border border-input bg-card px-2 text-xs"
                        value={sectionId}
                        onChange={(event) => onMove(Number(event.target.value))}
                    >
                        {sections.map((section) => (
                            <option key={section.id} value={section.id}>
                                {section.title}
                            </option>
                        ))}
                    </select>
                </label>
            ) : null}
            <Link
                href={item.settings_url}
                className="ml-auto inline-flex h-9 w-9 items-center justify-center sm:ml-0 sm:h-8 sm:w-8 rounded-md hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
                aria-label={`Settings for ${item.title}`}
            >
                <Settings2 className="h-4 w-4" />
            </Link>
            <Button
                size="icon"
                variant="ghost"
                className="h-9 w-9 sm:h-8 sm:w-8"
                aria-label={`Move ${item.title} up`}
                disabled={first}
                onClick={() => onStep(-1)}
            >
                <ArrowUp className="h-4 w-4" />
            </Button>
            <Button
                size="icon"
                variant="ghost"
                className="h-9 w-9 sm:h-8 sm:w-8"
                aria-label={`Move ${item.title} down`}
                disabled={last}
                onClick={() => onStep(1)}
            >
                <ArrowDown className="h-4 w-4" />
            </Button>
            {item.removable ? (
                <Button
                    size="icon"
                    variant="ghost"
                    className="h-8 w-8 text-destructive"
                    aria-label={`Remove ${item.title}`}
                    onClick={onRemove}
                >
                    <Trash2 className="h-4 w-4" />
                </Button>
            ) : null}
        </li>
    );
}

function SectionForm({ base, section, onDone }: { base: string; section: SectionOutline; onDone: () => void }) {
    return (
        <Form
            action={`${base}/sections/${section.id}`}
            method="put"
            className="grid gap-3"
            options={{ preserveScroll: true }}
            onSuccess={onDone}
            errorBag={`section-${section.id}`}
        >
            {({ errors, processing }) => (
                <>
                    <input type="hidden" name="_form" value={`section-${section.id}`} />
                    <Field label="Section title" htmlFor={`section-title-${section.id}`} error={errors.title}>
                        <Input id={`section-title-${section.id}`} name="title" defaultValue={section.title} required />
                    </Field>
                    <Field label="Summary" htmlFor={`section-summary-${section.id}`} error={errors.summary}>
                        <Textarea
                            id={`section-summary-${section.id}`}
                            name="summary"
                            defaultValue={section.summary ?? ''}
                            rows={2}
                        />
                    </Field>
                    <Checkbox name="visible" value="1" defaultChecked={section.visible} label="Visible to learners" />
                    <div className="flex gap-2">
                        <Button type="submit" size="sm" disabled={processing}>
                            Save section
                        </Button>
                        <Button size="sm" variant="ghost" onClick={onDone}>
                            Cancel
                        </Button>
                    </div>
                </>
            )}
        </Form>
    );
}

function SectionRestrictions({
    base,
    section,
    options,
    onDone,
}: {
    base: string;
    section: SectionOutline;
    options: { modules: ModuleOption[]; groups: NamedOption[]; groupings: NamedOption[] };
    onDone: () => void;
}) {
    const [rule, setRule] = useState<Restriction>(section.restrictions ?? emptyRestriction);
    const [saving, setSaving] = useState(false);
    const { errors } = usePage<SharedProps>().props;

    return (
        <div className="grid gap-2 rounded-md border bg-muted/30 p-3">
            <RestrictionBuilder
                value={rule}
                onChange={setRule}
                options={options}
                label={`Who can open ${section.title}`}
            />
            <InputError message={errors.restrictions} />
            <div className="flex gap-2">
                <Button
                    size="sm"
                    disabled={saving}
                    onClick={() => {
                        setSaving(true);
                        router.put(
                            `${base}/sections/${section.id}/restrictions`,
                            { restrictions: serializeRestriction(rule) },
                            {
                                preserveScroll: true,
                                onSuccess: onDone,
                                onFinish: () => setSaving(false),
                            },
                        );
                    }}
                >
                    Save access rules
                </Button>
                <Button size="sm" variant="ghost" onClick={onDone}>
                    Cancel
                </Button>
            </div>
        </div>
    );
}
