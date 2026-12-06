import { Form, Link } from '@inertiajs/react';
import { Upload } from 'lucide-react';
import { useState } from 'react';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input, Select } from '@/components/ui/form';
import { PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

import { type CourseBackup, backupStatus } from './Index';

interface Props {
    organizations: { id: number; name: string }[];
    courses: { id: number; title: string }[];
    restores: CourseBackup[];
}

export default function Restore({ organizations, courses, restores }: Props) {
    const [target, setTarget] = useState<'new' | 'merge'>('new');

    return (
        <AppLayout title="Restore a course">
            <PageHeader
                eyebrow="Courses"
                title="Restore a course"
                description="Restore an Athenemy backup (.zip), or import a Moodle course backup (.mbz). Restored courses start as drafts."
            />
            <div className="grid gap-6 lg:grid-cols-[1fr_320px]">
                <Card>
                    <CardHeader>
                        <CardTitle>Upload</CardTitle>
                        <CardDescription>
                            Moodle imports bring across sections, pages, labels, books, lessons, URLs, files and
                            quizzes; you'll get a list of anything that couldn't be converted.
                        </CardDescription>
                    </CardHeader>
                    <CardContent>
                        <Form action="/dashboard/restores" method="post" className="grid gap-4">
                            {({ errors, processing }) => (
                                <>
                                    <Field label="Backup file" htmlFor="file" error={errors.file}>
                                        <Input
                                            id="file"
                                            name="file"
                                            type="file"
                                            accept=".zip,.mbz"
                                            required
                                            className="py-1.5"
                                        />
                                    </Field>
                                    <fieldset className="grid gap-2">
                                        <legend className="text-sm font-medium">Restore into</legend>
                                        <label className="inline-flex items-center gap-2 text-sm">
                                            <input
                                                type="radio"
                                                name="target"
                                                value="new"
                                                checked={target === 'new'}
                                                onChange={() => setTarget('new')}
                                            />
                                            A new course
                                        </label>
                                        <label className="inline-flex items-center gap-2 text-sm">
                                            <input
                                                type="radio"
                                                name="target"
                                                value="merge"
                                                checked={target === 'merge'}
                                                onChange={() => setTarget('merge')}
                                            />
                                            An existing course (adds its sections after the current ones)
                                        </label>
                                    </fieldset>
                                    {target === 'merge' ? (
                                        <Field label="Course" htmlFor="course_id" error={errors.course_id}>
                                            <Select id="course_id" name="course_id" required>
                                                <option value="">Choose a course…</option>
                                                {courses.map((course) => (
                                                    <option key={course.id} value={course.id}>
                                                        {course.title}
                                                    </option>
                                                ))}
                                            </Select>
                                        </Field>
                                    ) : organizations.length > 0 ? (
                                        <Field
                                            label="Organisation"
                                            htmlFor="organization_id"
                                            error={errors.organization_id}
                                        >
                                            <Select id="organization_id" name="organization_id" defaultValue="">
                                                <option value="">Personal (no organisation)</option>
                                                {organizations.map((organization) => (
                                                    <option key={organization.id} value={organization.id}>
                                                        {organization.name}
                                                    </option>
                                                ))}
                                            </Select>
                                        </Field>
                                    ) : null}
                                    <Checkbox
                                        name="include_user_data"
                                        value="1"
                                        label="Restore user data when the backup has it"
                                    />
                                    <div>
                                        <Button type="submit" disabled={processing}>
                                            <Upload className="h-4 w-4" aria-hidden="true" />{' '}
                                            {processing ? 'Uploading…' : 'Restore'}
                                        </Button>
                                    </div>
                                </>
                            )}
                        </Form>
                    </CardContent>
                </Card>
                <Card className="h-fit">
                    <CardHeader>
                        <CardTitle className="text-base">Recent restores</CardTitle>
                    </CardHeader>
                    <CardContent>
                        {restores.length === 0 ? (
                            <p className="text-sm text-muted-foreground">None yet.</p>
                        ) : (
                            <ul className="grid gap-2 text-sm">
                                {restores.map((restore) => (
                                    <li key={restore.id} className="flex items-center justify-between gap-2">
                                        <Link
                                            href={`/dashboard/restores/${restore.id}`}
                                            className="truncate text-primary hover:underline"
                                        >
                                            {restore.filename}
                                        </Link>
                                        <Badge variant={backupStatus[restore.status]}>{restore.status}</Badge>
                                    </li>
                                ))}
                            </ul>
                        )}
                        {restores[0] ? (
                            <p className="mt-3 text-xs text-muted-foreground">
                                Latest {formatDateTime(restores[0].created_at)}
                            </p>
                        ) : null}
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
