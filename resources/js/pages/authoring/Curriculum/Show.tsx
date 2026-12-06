import { Form, Link, router, usePage } from '@inertiajs/react';
import {
    ArrowDown,
    ArrowUp,
    ChevronsDown,
    ChevronsUp,
    Eye,
    EyeOff,
    FileText,
    GripVertical,
    Paperclip,
    Pencil,
    Plus,
    Trash2,
    Video,
} from 'lucide-react';
import { useEffect, useState, type DragEvent } from 'react';

import { CourseNav } from '@/components/authoring/course-nav';
import { ReadinessPanel } from '@/components/authoring/readiness-panel';
import type { Course, Readiness } from '@/components/authoring/types';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input, InputError, Textarea } from '@/components/ui/form';
import { EmptyState } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDate } from '@/lib/utils';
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

interface SectionOutline {
    id: number;
    title: string;
    summary: string | null;
    visible: boolean;
    lessons: LessonOutline[];
}

interface Props {
    course: Course;
    sections: SectionOutline[];
    readiness: Readiness;
}

type DragItem = { kind: 'section'; id: number } | { kind: 'lesson'; id: number };

function moveSection(sections: SectionOutline[], from: number, to: number) {
    if (to < 0 || to >= sections.length) return sections;
    const next = [...sections];
    const [moved] = next.splice(from, 1);
    next.splice(to, 0, moved);
    return next;
}

/** Moves a lesson up/down within its section, crossing into the neighbouring section at the edges. */
function stepLesson(sections: SectionOutline[], lessonId: number, direction: -1 | 1) {
    const next = sections.map((section) => ({ ...section, lessons: [...section.lessons] }));
    const sectionIndex = next.findIndex((section) => section.lessons.some((lesson) => lesson.id === lessonId));
    if (sectionIndex === -1) return sections;
    const lessons = next[sectionIndex].lessons;
    const index = lessons.findIndex((lesson) => lesson.id === lessonId);
    const target = index + direction;

    if (target >= 0 && target < lessons.length) {
        const [moved] = lessons.splice(index, 1);
        lessons.splice(target, 0, moved);
        return next;
    }

    const neighbour = next[sectionIndex + direction];
    if (!neighbour) return sections;
    const [moved] = lessons.splice(index, 1);
    if (direction === -1) neighbour.lessons.push(moved);
    else neighbour.lessons.unshift(moved);
    return next;
}

function placeLesson(sections: SectionOutline[], lessonId: number, sectionId: number, beforeLessonId: number | null) {
    const next = sections.map((section) => ({
        ...section,
        lessons: section.lessons.filter((lesson) => lesson.id !== lessonId),
    }));
    const moved = sections.flatMap((section) => section.lessons).find((lesson) => lesson.id === lessonId);
    const target = next.find((section) => section.id === sectionId);
    if (!moved || !target) return sections;
    const index = beforeLessonId === null ? -1 : target.lessons.findIndex((lesson) => lesson.id === beforeLessonId);
    if (index === -1) target.lessons.push(moved);
    else target.lessons.splice(index, 0, moved);
    return next;
}

export default function Curriculum({ course, sections: initial, readiness }: Props) {
    const { errors } = usePage<SharedProps>().props;
    const [sections, setSections] = useState(initial);
    const [dirty, setDirty] = useState(false);
    const [dragging, setDragging] = useState<DragItem | null>(null);
    const [announcement, setAnnouncement] = useState('');
    const [editingSection, setEditingSection] = useState<number | null>(null);
    const base = `/dashboard/courses/${course.slug}`;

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
                    lessons: section.lessons.map((lesson) => lesson.id),
                })),
            },
            { preserveScroll: true },
        );
    };

    const dropOnSection = (event: DragEvent, sectionId: number, beforeLessonId: number | null) => {
        event.preventDefault();
        event.stopPropagation();
        if (!dragging) return;
        if (dragging.kind === 'lesson') {
            update(placeLesson(sections, dragging.id, sectionId, beforeLessonId), 'Lesson moved.');
        } else {
            const from = sections.findIndex((section) => section.id === dragging.id);
            const to = sections.findIndex((section) => section.id === sectionId);
            update(moveSection(sections, from, to), 'Section moved.');
        }
        setDragging(null);
    };

    const totalLessons = sections.reduce((sum, section) => sum + section.lessons.length, 0);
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
                            {sections.length} sections · {totalLessons} lessons · {totalMinutes} min. Drag items, or use
                            the arrow buttons, then save the order.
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
                        >
                            <CardHeader className="flex-row items-start gap-2 pb-3">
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
                                        <Form
                                            action={`${base}/sections/${section.id}`}
                                            method="put"
                                            className="grid gap-3"
                                            options={{ preserveScroll: true }}
                                            onSuccess={() => setEditingSection(null)}
                                            errorBag={`section-${section.id}`}
                                        >
                                            {({ errors, processing }) => (
                                                <>
                                                    <input type="hidden" name="_form" value={`section-${section.id}`} />
                                                    <Field
                                                        label="Section title"
                                                        htmlFor={`section-title-${section.id}`}
                                                        error={errors.title}
                                                    >
                                                        <Input
                                                            id={`section-title-${section.id}`}
                                                            name="title"
                                                            defaultValue={section.title}
                                                            required
                                                        />
                                                    </Field>
                                                    <Field
                                                        label="Summary"
                                                        htmlFor={`section-summary-${section.id}`}
                                                        error={errors.summary}
                                                    >
                                                        <Textarea
                                                            id={`section-summary-${section.id}`}
                                                            name="summary"
                                                            defaultValue={section.summary ?? ''}
                                                            rows={2}
                                                        />
                                                    </Field>
                                                    <Checkbox
                                                        name="visible"
                                                        value="1"
                                                        defaultChecked={section.visible}
                                                        label="Visible to learners"
                                                    />
                                                    <div className="flex gap-2">
                                                        <Button type="submit" size="sm" disabled={processing}>
                                                            Save section
                                                        </Button>
                                                        <Button
                                                            size="sm"
                                                            variant="ghost"
                                                            onClick={() => setEditingSection(null)}
                                                        >
                                                            Cancel
                                                        </Button>
                                                    </div>
                                                </>
                                            )}
                                        </Form>
                                    ) : (
                                        <>
                                            <CardTitle className="flex flex-wrap items-center gap-2 text-base">
                                                <span className="text-muted-foreground tabular-nums">
                                                    {sectionIndex + 1}.
                                                </span>{' '}
                                                {section.title}
                                                {!section.visible ? (
                                                    <Badge variant="secondary">
                                                        <EyeOff className="mr-1 h-3 w-3" aria-hidden="true" /> Hidden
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
                                    <div className="flex shrink-0 gap-1">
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
                                {section.lessons.length === 0 ? (
                                    <p className="rounded-md border border-dashed px-3 py-4 text-center text-sm text-muted-foreground">
                                        No lessons yet. Drop a lesson here or add one below.
                                    </p>
                                ) : (
                                    <ol className="grid gap-1.5">
                                        {section.lessons.map((lesson, lessonIndex) => {
                                            const first = sectionIndex === 0 && lessonIndex === 0;
                                            const last =
                                                sectionIndex === sections.length - 1 &&
                                                lessonIndex === section.lessons.length - 1;
                                            return (
                                                <li
                                                    key={lesson.id}
                                                    draggable
                                                    onDragStart={(event) => {
                                                        event.stopPropagation();
                                                        setDragging({ kind: 'lesson', id: lesson.id });
                                                    }}
                                                    onDragEnd={() => setDragging(null)}
                                                    onDragOver={(event) => event.preventDefault()}
                                                    onDrop={(event) => dropOnSection(event, section.id, lesson.id)}
                                                    className="flex items-center gap-2 rounded-md border bg-background px-2 py-2"
                                                >
                                                    <GripVertical
                                                        className="h-4 w-4 shrink-0 cursor-grab text-muted-foreground"
                                                        aria-hidden="true"
                                                    />
                                                    <div className="min-w-0 flex-1">
                                                        <Link
                                                            href={`${base}/lessons/${lesson.id}/edit`}
                                                            className="block truncate text-sm font-medium hover:underline"
                                                        >
                                                            {lesson.title}
                                                        </Link>
                                                        <div className="mt-0.5 flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
                                                            {lesson.duration_minutes > 0 ? (
                                                                <span>{lesson.duration_minutes} min</span>
                                                            ) : null}
                                                            {lesson.has_content ? (
                                                                <span className="inline-flex items-center gap-1">
                                                                    <FileText className="h-3 w-3" aria-hidden="true" />{' '}
                                                                    Notes
                                                                </span>
                                                            ) : null}
                                                            {lesson.has_video ? (
                                                                <span className="inline-flex items-center gap-1">
                                                                    <Video className="h-3 w-3" aria-hidden="true" />{' '}
                                                                    Video
                                                                </span>
                                                            ) : null}
                                                            {lesson.resources > 0 ? (
                                                                <span className="inline-flex items-center gap-1">
                                                                    <Paperclip className="h-3 w-3" aria-hidden="true" />{' '}
                                                                    {lesson.resources}
                                                                </span>
                                                            ) : null}
                                                            {!lesson.has_content && !lesson.has_video ? (
                                                                <Badge variant="warning">Empty</Badge>
                                                            ) : null}
                                                            {lesson.preview ? (
                                                                <Badge variant="outline">
                                                                    <Eye className="mr-1 h-3 w-3" aria-hidden="true" />{' '}
                                                                    Preview
                                                                </Badge>
                                                            ) : null}
                                                            {!lesson.visible ? (
                                                                <Badge variant="secondary">Hidden</Badge>
                                                            ) : null}
                                                            {lesson.available_from ? (
                                                                <span>Opens {formatDate(lesson.available_from)}</span>
                                                            ) : null}
                                                        </div>
                                                    </div>
                                                    <Button
                                                        size="icon"
                                                        variant="ghost"
                                                        className="h-8 w-8"
                                                        aria-label={`Move lesson ${lesson.title} up`}
                                                        disabled={first}
                                                        onClick={() =>
                                                            update(
                                                                stepLesson(sections, lesson.id, -1),
                                                                `${lesson.title} moved up.`,
                                                            )
                                                        }
                                                    >
                                                        <ArrowUp className="h-4 w-4" />
                                                    </Button>
                                                    <Button
                                                        size="icon"
                                                        variant="ghost"
                                                        className="h-8 w-8"
                                                        aria-label={`Move lesson ${lesson.title} down`}
                                                        disabled={last}
                                                        onClick={() =>
                                                            update(
                                                                stepLesson(sections, lesson.id, 1),
                                                                `${lesson.title} moved down.`,
                                                            )
                                                        }
                                                    >
                                                        <ArrowDown className="h-4 w-4" />
                                                    </Button>
                                                </li>
                                            );
                                        })}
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
                                            <div className="flex gap-2">
                                                <input type="hidden" name="_form" value={`lesson-${section.id}`} />
                                                <input type="hidden" name="section_id" value={section.id} />
                                                <Input
                                                    name="title"
                                                    placeholder="New lesson title"
                                                    aria-label={`New lesson in ${section.title}`}
                                                    required
                                                    disabled={dirty}
                                                />
                                                <Button
                                                    type="submit"
                                                    size="default"
                                                    variant="outline"
                                                    disabled={processing || dirty}
                                                >
                                                    <Plus className="h-4 w-4" aria-hidden="true" /> Lesson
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
                                                placeholder="e.g. Week 1 — Foundations"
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

                <aside>
                    <Card>
                        <CardHeader>
                            <CardTitle className="text-base">Publish readiness</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <ReadinessPanel readiness={readiness} compact />
                        </CardContent>
                    </Card>
                </aside>
            </div>
        </AppLayout>
    );
}
