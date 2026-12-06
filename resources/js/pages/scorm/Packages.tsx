import { Form, router } from '@inertiajs/react';
import { PackageOpen, Trash2 } from 'lucide-react';

import { CourseManageTabs, type CourseRef } from '@/components/social/course-tabs';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, Select } from '@/components/ui/form';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDate } from '@/lib/utils';

interface PackageRow {
    id: number;
    title: string;
    identifier: string | null;
    version: string | null;
    status: 'ready' | 'disabled';
    launch_path: string | null;
    lesson_id: number | null;
    lesson_title: string | null;
    learners: number;
    completions: number;
    created_at: string;
}

interface LessonOption {
    id: number;
    title: string;
    section_title: string;
}

interface Props {
    course: CourseRef;
    packages: PackageRow[];
    lessons: LessonOption[];
}

function LessonSelect({
    id,
    lessons,
    defaultValue,
}: {
    id: string;
    lessons: LessonOption[];
    defaultValue?: number | null;
}) {
    return (
        <Select id={id} name="lesson_id" defaultValue={defaultValue ?? ''}>
            <option value="">Course-level (optional for completion)</option>
            {lessons.map((lesson) => (
                <option key={lesson.id} value={lesson.id}>
                    {lesson.section_title} — {lesson.title}
                </option>
            ))}
        </Select>
    );
}

export default function Packages({ course, packages, lessons }: Props) {
    const base = `/dashboard/courses/${course.slug}/packages`;

    return (
        <AppLayout title={`${course.title} · SCORM`}>
            <PageHeader
                eyebrow={course.title}
                title="SCORM packages"
                description="Import single-SCO SCORM 1.2 packages. Content runs in an isolated sandbox and reports progress back to Athenemy."
            />
            <CourseManageTabs course={course} />

            <Card className="mb-6">
                <CardHeader>
                    <CardTitle>Upload a package</CardTitle>
                    <CardDescription>
                        ZIP up to 20 MB containing <code>imsmanifest.xml</code> at its root. Attaching it to a lesson
                        makes completing the package required for that lesson.
                    </CardDescription>
                </CardHeader>
                <CardContent>
                    <Form action={base} method="post" className="grid gap-4 md:grid-cols-3" resetOnSuccess>
                        {({ errors, processing, progress }) => (
                            <>
                                <Field
                                    label="Package (.zip)"
                                    htmlFor="package"
                                    error={errors.package}
                                    className="md:col-span-3"
                                >
                                    <Input
                                        id="package"
                                        name="package"
                                        type="file"
                                        accept=".zip,application/zip"
                                        required
                                        className="py-2"
                                    />
                                </Field>
                                <Field
                                    label="Title (optional)"
                                    htmlFor="title"
                                    error={errors.title}
                                    hint="Defaults to the manifest title."
                                >
                                    <Input id="title" name="title" maxLength={255} />
                                </Field>
                                <Field
                                    label="Lesson"
                                    htmlFor="lesson_id"
                                    error={errors.lesson_id}
                                    className="md:col-span-2"
                                >
                                    <LessonSelect id="lesson_id" lessons={lessons} />
                                </Field>
                                <div className="flex items-center gap-3 md:col-span-3">
                                    <Button type="submit" disabled={processing}>
                                        {processing ? 'Validating…' : 'Import package'}
                                    </Button>
                                    {progress ? (
                                        <span role="status" className="text-sm text-muted-foreground">
                                            Uploading {progress.percentage}%
                                        </span>
                                    ) : null}
                                </div>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>

            {packages.length === 0 ? (
                <EmptyState
                    icon={<PackageOpen className="h-8 w-8" />}
                    title="No packages yet"
                    description="Uploaded packages appear here with learner completion counts."
                />
            ) : (
                <Table>
                    <thead>
                        <tr>
                            <Th>Package</Th>
                            <Th>Settings</Th>
                            <Th className="text-right">Learners</Th>
                            <Th>
                                <span className="sr-only">Actions</span>
                            </Th>
                        </tr>
                    </thead>
                    <tbody>
                        {packages.map((item) => (
                            <tr key={item.id}>
                                <Td>
                                    <div className="font-medium">{item.title}</div>
                                    <div className="mt-1 flex flex-wrap gap-2 text-xs text-muted-foreground">
                                        <span>SCORM {item.version ?? '1.2'}</span>
                                        <span>Launch: {item.launch_path}</span>
                                        <span>Added {formatDate(item.created_at)}</span>
                                    </div>
                                    <Badge variant={item.status === 'ready' ? 'success' : 'secondary'} className="mt-2">
                                        {item.status === 'ready' ? 'Enabled' : 'Disabled'}
                                    </Badge>
                                </Td>
                                <Td className="min-w-72">
                                    <Form
                                        action={`${base}/${item.id}`}
                                        method="put"
                                        className="grid gap-2"
                                        options={{ preserveScroll: true }}
                                    >
                                        {({ errors, processing }) => (
                                            <>
                                                <label className="sr-only" htmlFor={`title-${item.id}`}>
                                                    Title
                                                </label>
                                                <Input
                                                    id={`title-${item.id}`}
                                                    name="title"
                                                    defaultValue={item.title}
                                                    required
                                                />
                                                <label className="sr-only" htmlFor={`lesson-${item.id}`}>
                                                    Lesson
                                                </label>
                                                <LessonSelect
                                                    id={`lesson-${item.id}`}
                                                    lessons={lessons}
                                                    defaultValue={item.lesson_id}
                                                />
                                                <label className="sr-only" htmlFor={`status-${item.id}`}>
                                                    Status
                                                </label>
                                                <Select
                                                    id={`status-${item.id}`}
                                                    name="status"
                                                    defaultValue={item.status}
                                                >
                                                    <option value="ready">Enabled</option>
                                                    <option value="disabled">Disabled</option>
                                                </Select>
                                                {errors.lesson_id ? (
                                                    <p className="text-sm text-destructive">{errors.lesson_id}</p>
                                                ) : null}
                                                <Button type="submit" size="sm" variant="outline" disabled={processing}>
                                                    Save
                                                </Button>
                                            </>
                                        )}
                                    </Form>
                                </Td>
                                <Td className="text-right tabular-nums">
                                    {item.completions}/{item.learners}
                                    <div className="text-xs text-muted-foreground">completed</div>
                                </Td>
                                <Td className="text-right">
                                    <Button
                                        variant="ghost"
                                        size="icon"
                                        aria-label={`Delete ${item.title}`}
                                        onClick={() => {
                                            if (confirm(`Delete "${item.title}"? Learner attempts will be removed.`)) {
                                                router.delete(`${base}/${item.id}`, { preserveScroll: true });
                                            }
                                        }}
                                    >
                                        <Trash2 className="h-4 w-4" />
                                    </Button>
                                </Td>
                            </tr>
                        ))}
                    </tbody>
                </Table>
            )}
        </AppLayout>
    );
}
