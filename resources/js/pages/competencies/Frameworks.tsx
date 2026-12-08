import { Form, Link } from '@inertiajs/react';
import { Network } from 'lucide-react';

import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, Textarea } from '@/components/ui/form';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

interface Framework {
    id: number;
    name: string;
    id_number: string;
    description: string | null;
    competencies: number;
    courses: number;
}

interface Props {
    organization: { id: number; name: string };
    frameworks: Framework[];
}

export default function Frameworks({ organization, frameworks }: Props) {
    const scope = `organization=${organization.id}`;

    return (
        <AppLayout title="Competency frameworks">
            <PageHeader
                eyebrow={organization.name}
                title="Competency frameworks"
                description="Define the skills your organisation develops, link them to courses, and track proficiency."
                actions={
                    <LinkButton href="/dashboard/learning-plans/templates" variant="outline">
                        Learning plan templates
                    </LinkButton>
                }
            />

            <Card className="mb-6">
                <CardContent className="pt-6">
                    {frameworks.length === 0 ? (
                        <EmptyState
                            icon={<Network className="h-8 w-8" />}
                            title="No frameworks yet"
                            description="Create one below, or import a framework exported from Moodle."
                        />
                    ) : (
                        <Table>
                            <thead>
                                <tr>
                                    <Th>Framework</Th>
                                    <Th>ID number</Th>
                                    <Th className="text-right">Competencies</Th>
                                    <Th className="text-right">Courses</Th>
                                </tr>
                            </thead>
                            <tbody>
                                {frameworks.map((framework) => (
                                    <tr key={framework.id}>
                                        <Td>
                                            <Link
                                                href={`/dashboard/competencies/${framework.id}`}
                                                className="font-medium hover:underline"
                                            >
                                                {framework.name}
                                            </Link>
                                            {framework.description ? (
                                                <p className="text-xs text-muted-foreground">{framework.description}</p>
                                            ) : null}
                                        </Td>
                                        <Td className="font-mono text-xs">{framework.id_number}</Td>
                                        <Td className="text-right tabular-nums">{framework.competencies}</Td>
                                        <Td className="text-right tabular-nums">{framework.courses}</Td>
                                    </tr>
                                ))}
                            </tbody>
                        </Table>
                    )}
                </CardContent>
            </Card>

            <div className="grid gap-6 lg:grid-cols-2">
                <Card>
                    <CardHeader>
                        <CardTitle>New framework</CardTitle>
                    </CardHeader>
                    <CardContent>
                        <Form action={`/dashboard/competencies?${scope}`} method="post" className="grid gap-3">
                            {({ errors, processing }) => (
                                <>
                                    <Field label="Name" htmlFor="framework-name" error={errors.name}>
                                        <Input id="framework-name" name="name" required maxLength={255} />
                                    </Field>
                                    <Field label="ID number" htmlFor="framework-id" error={errors.id_number}>
                                        <Input id="framework-id" name="id_number" required maxLength={100} />
                                    </Field>
                                    <Field
                                        label="Description"
                                        htmlFor="framework-description"
                                        error={errors.description}
                                    >
                                        <Textarea id="framework-description" name="description" rows={2} />
                                    </Field>
                                    <Field
                                        label="Proficiency scale"
                                        htmlFor="framework-scale"
                                        error={errors.scale}
                                        hint="Lowest first, comma-separated; mark proficient levels with *. Leave blank for Not yet competent / Competent* / Proficient*."
                                    >
                                        <Input
                                            id="framework-scale"
                                            name="scale"
                                            placeholder="Not yet, Competent*, Proficient*"
                                        />
                                    </Field>
                                    <div>
                                        <Button type="submit" disabled={processing}>
                                            Create framework
                                        </Button>
                                    </div>
                                </>
                            )}
                        </Form>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>Import from Moodle</CardTitle>
                        <CardDescription>
                            Upload a CSV exported from Moodle's competency framework export (one framework per file).
                        </CardDescription>
                    </CardHeader>
                    <CardContent>
                        <Form action={`/dashboard/competencies/import?${scope}`} method="post" className="grid gap-3">
                            {({ errors, processing }) => (
                                <>
                                    <Field label="Framework CSV" htmlFor="framework-file" error={errors.file}>
                                        <Input
                                            id="framework-file"
                                            name="file"
                                            type="file"
                                            accept=".csv,text/csv"
                                            required
                                            className="py-1.5"
                                        />
                                    </Field>
                                    <div>
                                        <Button type="submit" variant="outline" disabled={processing}>
                                            Import framework
                                        </Button>
                                    </div>
                                </>
                            )}
                        </Form>
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
