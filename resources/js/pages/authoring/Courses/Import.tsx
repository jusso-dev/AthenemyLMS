import { Form } from '@inertiajs/react';
import { FileUp, Presentation } from 'lucide-react';

import type { OrganizationOption } from '@/components/authoring/types';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, Select } from '@/components/ui/form';
import { PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

export default function ImportCourse({
    organizations,
    format,
}: {
    organizations: OrganizationOption[];
    format: string;
}) {
    return (
        <AppLayout title="Import course">
            <PageHeader
                eyebrow="Teach"
                title="Import a course"
                description="Bring in a course exported from Athenemy, or build one from a PowerPoint deck."
            />
            <Card className="max-w-2xl">
                <CardHeader>
                    <CardTitle>Course export file</CardTitle>
                    <CardDescription>
                        Upload a <code>.athenemy-course.json</code> file ({format}). The course is created as a draft
                        you own. Sections, lessons, video links, and resource links are copied; uploaded files stay at
                        their original URLs.
                    </CardDescription>
                </CardHeader>
                <CardContent>
                    <Form action="/dashboard/courses/import" method="post" className="grid gap-4">
                        {({ errors, processing }) => (
                            <>
                                <Field label="Export file" htmlFor="file" error={errors.file}>
                                    <Input
                                        id="file"
                                        name="file"
                                        type="file"
                                        accept=".json,application/json"
                                        required
                                        className="py-2"
                                    />
                                </Field>
                                <Field label="Organisation" htmlFor="organization_id" error={errors.organization_id}>
                                    <Select id="organization_id" name="organization_id" defaultValue="">
                                        <option value="">Personal (no organisation)</option>
                                        {organizations.map((organization) => (
                                            <option key={organization.id} value={organization.id}>
                                                {organization.name}
                                            </option>
                                        ))}
                                    </Select>
                                </Field>
                                <div>
                                    <Button type="submit" disabled={processing}>
                                        <FileUp className="h-4 w-4" aria-hidden="true" />
                                        {processing ? 'Importing…' : 'Import as draft'}
                                    </Button>
                                </div>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>

            <Card className="mt-6 max-w-2xl">
                <CardHeader>
                    <CardTitle>PowerPoint presentation</CardTitle>
                    <CardDescription>
                        Upload a <code>.pptx</code> deck (40 MB max). Each slide becomes a draft lesson with its text,
                        bullet points, speaker notes, and images, ready for you to edit.
                    </CardDescription>
                </CardHeader>
                <CardContent>
                    <Form action="/dashboard/courses/import/presentation" method="post" className="grid gap-4">
                        {({ errors, processing, progress }) => (
                            <>
                                <Field label="Presentation" htmlFor="presentation" error={errors.presentation}>
                                    <Input
                                        id="presentation"
                                        name="presentation"
                                        type="file"
                                        accept=".pptx,application/vnd.openxmlformats-officedocument.presentationml.presentation"
                                        required
                                        className="py-2"
                                    />
                                </Field>
                                <Field
                                    label="Organisation"
                                    htmlFor="presentation_organization_id"
                                    error={errors.organization_id}
                                >
                                    <Select id="presentation_organization_id" name="organization_id" defaultValue="">
                                        <option value="">Personal (no organisation)</option>
                                        {organizations.map((organization) => (
                                            <option key={organization.id} value={organization.id}>
                                                {organization.name}
                                            </option>
                                        ))}
                                    </Select>
                                </Field>
                                {progress ? (
                                    <progress
                                        value={progress.percentage}
                                        max={100}
                                        className="w-full"
                                        aria-label="Upload progress"
                                    />
                                ) : null}
                                <div>
                                    <Button type="submit" disabled={processing}>
                                        <Presentation className="h-4 w-4" aria-hidden="true" />
                                        {processing ? 'Importing…' : 'Import presentation'}
                                    </Button>
                                </div>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>
        </AppLayout>
    );
}
