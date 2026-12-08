import { Form, Link } from '@inertiajs/react';
import { AlertTriangle } from 'lucide-react';

import { CourseNav } from '@/components/authoring/course-nav';
import type { Course } from '@/components/authoring/types';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, InputError } from '@/components/ui/form';
import AppLayout from '@/layouts/app-layout';

type LessonState = 'current' | 'outdated' | 'edited' | 'missing';

interface LessonDiff {
    index: number;
    title: string;
    state: LessonState;
    lesson_id: number | null;
    current_content: string | null;
    template_content: string;
    selected: boolean;
}

interface Props {
    course: Course;
    preview: {
        template_id: string;
        template_title: string;
        course_version: number | null;
        template_version: number;
        lessons: LessonDiff[];
    };
}

const stateLabel: Record<LessonState, { text: string; variant: 'success' | 'warning' | 'destructive' | 'secondary' }> =
    {
        current: { text: 'Up to date', variant: 'success' },
        outdated: { text: 'Template changed', variant: 'warning' },
        edited: { text: 'Edited locally', variant: 'destructive' },
        missing: { text: 'Not in course', variant: 'secondary' },
    };

export default function TemplateReset({ course, preview }: Props) {
    const base = `/dashboard/courses/${course.slug}`;

    return (
        <AppLayout title={`${course.title} · Reset from template`}>
            <CourseNav course={course} />
            <Card>
                <CardHeader>
                    <CardTitle>Reset from “{preview.template_title}”</CardTitle>
                    <CardDescription>
                        Course is on template v{preview.course_version ?? 1}; the library has v
                        {preview.template_version}. Ticked lessons are replaced with the template text. Enrolments,
                        progress and lessons you leave unticked are kept.
                    </CardDescription>
                </CardHeader>
                <CardContent>
                    <Form action={`${base}/template-reset`} method="post" className="grid gap-4">
                        {({ errors, processing }) => (
                            <>
                                <ul className="grid gap-3">
                                    {preview.lessons.map((lesson) => (
                                        <li key={lesson.index} className="rounded-md border p-3">
                                            <div className="flex flex-wrap items-center justify-between gap-2">
                                                {lesson.state === 'current' ? (
                                                    <span className="text-sm font-medium">{lesson.title}</span>
                                                ) : (
                                                    <Checkbox
                                                        name="lessons[]"
                                                        value={lesson.index}
                                                        defaultChecked={lesson.selected}
                                                        label={<span className="font-medium">{lesson.title}</span>}
                                                    />
                                                )}
                                                <Badge variant={stateLabel[lesson.state].variant}>
                                                    {stateLabel[lesson.state].text}
                                                </Badge>
                                            </div>
                                            {lesson.state !== 'current' ? (
                                                <details className="mt-2 text-sm">
                                                    <summary className="cursor-pointer text-primary">Compare</summary>
                                                    <div className="mt-2 grid gap-3 md:grid-cols-2">
                                                        <div>
                                                            <p className="mb-1 text-xs font-medium text-muted-foreground">
                                                                In this course
                                                            </p>
                                                            <pre className="max-h-64 overflow-auto rounded bg-muted p-2 text-xs whitespace-pre-wrap">
                                                                {lesson.current_content ?? '(missing)'}
                                                            </pre>
                                                        </div>
                                                        <div>
                                                            <p className="mb-1 text-xs font-medium text-muted-foreground">
                                                                Template
                                                            </p>
                                                            <pre className="max-h-64 overflow-auto rounded bg-muted p-2 text-xs whitespace-pre-wrap">
                                                                {lesson.template_content}
                                                            </pre>
                                                        </div>
                                                    </div>
                                                </details>
                                            ) : null}
                                        </li>
                                    ))}
                                </ul>
                                <InputError message={errors.lessons} />
                                <div
                                    role="note"
                                    className="flex items-start gap-2 rounded-md border border-warning/25 bg-warning-soft p-3 text-sm text-foreground"
                                >
                                    <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0" aria-hidden="true" />
                                    <Checkbox
                                        name="confirmed"
                                        value="1"
                                        label="I understand the ticked lessons will be overwritten, including any local edits I ticked."
                                    />
                                </div>
                                <InputError message={errors.confirmed} />
                                <div className="flex gap-2">
                                    <Button type="submit" variant="destructive" disabled={processing}>
                                        Reset selected lessons
                                    </Button>
                                    <Link
                                        href={`${base}/edit`}
                                        className="self-center text-sm text-primary hover:underline"
                                    >
                                        Cancel
                                    </Link>
                                </div>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>
        </AppLayout>
    );
}
