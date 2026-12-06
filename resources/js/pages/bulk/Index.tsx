import { Form, Link } from '@inertiajs/react';
import { Download, Upload } from 'lucide-react';
import { useState } from 'react';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, Select } from '@/components/ui/form';
import { PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

export interface BulkImport {
    id: number;
    kind: 'users' | 'courses' | 'enrollments';
    filename: string;
    status: 'previewed' | 'queued' | 'running' | 'completed' | 'failed';
    total_rows: number;
    processed_rows: number;
    created_count: number;
    updated_count: number;
    error_count: number;
    errors: { row: number; message: string }[];
    created_at: string;
    finished_at: string | null;
}

interface Props {
    imports: BulkImport[];
    organizations: { id: number; name: string; slug: string }[];
    organization: number | null;
    site_admin: boolean;
    kinds: { key: BulkImport['kind']; columns: string[]; required: string[] }[];
    inline_rows: number;
}

const kindLabels: Record<BulkImport['kind'], string> = {
    users: 'Users (create/update, enrol, add to organisations and cohorts)',
    courses: 'Courses (create/update by short name)',
    enrollments: 'Enrolments (enrol or unenrol by email and course)',
};

export const statusVariant = {
    previewed: 'secondary',
    queued: 'outline',
    running: 'warning',
    completed: 'success',
    failed: 'destructive',
} as const;

export default function BulkIndex({ imports, organizations, organization, site_admin, kinds, inline_rows }: Props) {
    const [kind, setKind] = useState<BulkImport['kind']>('users');
    const current = kinds.find((item) => item.key === kind) ?? kinds[0];

    return (
        <AppLayout title="Bulk import">
            <PageHeader
                eyebrow="Administration"
                title="Bulk import"
                description="Upload a CSV, review a dry-run preview with row-by-row errors, then commit. Nothing changes until you commit."
            />
            <div className="grid gap-6 lg:grid-cols-[1fr_360px]">
                <Card>
                    <CardHeader>
                        <CardTitle>Upload a CSV</CardTitle>
                        <CardDescription>
                            Files over {inline_rows} rows run in the background with live progress.
                        </CardDescription>
                    </CardHeader>
                    <CardContent>
                        <Form action="/dashboard/admin/imports" method="post" className="grid gap-4">
                            {({ errors, processing }) => (
                                <>
                                    <Field label="What are you importing?" htmlFor="kind" error={errors.kind}>
                                        <Select
                                            id="kind"
                                            name="kind"
                                            value={kind}
                                            onChange={(event) => setKind(event.target.value as BulkImport['kind'])}
                                        >
                                            {kinds.map((item) => (
                                                <option key={item.key} value={item.key}>
                                                    {kindLabels[item.key]}
                                                </option>
                                            ))}
                                        </Select>
                                    </Field>
                                    {organizations.length > 0 ? (
                                        <Field
                                            label="Organisation"
                                            htmlFor="organization_id"
                                            error={errors.organization_id}
                                            hint={
                                                site_admin
                                                    ? 'Optional for site admins.'
                                                    : 'Rows are limited to this organisation.'
                                            }
                                        >
                                            <Select
                                                id="organization_id"
                                                name="organization_id"
                                                defaultValue={organization ?? (site_admin ? '' : organizations[0].id)}
                                            >
                                                {site_admin ? <option value="">Whole site</option> : null}
                                                {organizations.map((item) => (
                                                    <option key={item.id} value={item.id}>
                                                        {item.name}
                                                    </option>
                                                ))}
                                            </Select>
                                        </Field>
                                    ) : null}
                                    <Field label="CSV file" htmlFor="file" error={errors.file}>
                                        <Input
                                            id="file"
                                            name="file"
                                            type="file"
                                            accept=".csv,text/csv"
                                            required
                                            className="py-1.5"
                                        />
                                    </Field>
                                    <div>
                                        <Button type="submit" disabled={processing}>
                                            <Upload className="h-4 w-4" aria-hidden="true" />
                                            {processing ? 'Checking…' : 'Preview import'}
                                        </Button>
                                    </div>
                                </>
                            )}
                        </Form>
                    </CardContent>
                </Card>
                <Card className="h-fit">
                    <CardHeader>
                        <CardTitle className="text-base">Columns</CardTitle>
                        <CardDescription>The first row must be a header. Required columns are marked.</CardDescription>
                    </CardHeader>
                    <CardContent className="grid gap-3">
                        <ul className="flex flex-wrap gap-1.5">
                            {current.columns.map((column) => (
                                <li key={column}>
                                    <Badge variant={current.required.includes(column) ? 'default' : 'outline'}>
                                        {column}
                                        {current.required.includes(column) ? (
                                            <span className="sr-only"> (required)</span>
                                        ) : null}
                                    </Badge>
                                </li>
                            ))}
                        </ul>
                        <a
                            href={`/dashboard/admin/imports/templates/${kind}`}
                            className="inline-flex items-center gap-2 text-sm text-primary hover:underline"
                        >
                            <Download className="h-4 w-4" aria-hidden="true" /> Download a template
                        </a>
                    </CardContent>
                </Card>
            </div>

            {imports.length > 0 ? (
                <section className="mt-8" aria-labelledby="recent-imports">
                    <h2 id="recent-imports" className="mb-3 font-semibold">
                        Recent imports
                    </h2>
                    <Table>
                        <thead>
                            <tr>
                                <Th>File</Th>
                                <Th>Type</Th>
                                <Th>Status</Th>
                                <Th>Rows</Th>
                                <Th>Started</Th>
                            </tr>
                        </thead>
                        <tbody>
                            {imports.map((item) => (
                                <tr key={item.id}>
                                    <Td>
                                        <Link
                                            href={`/dashboard/admin/imports/${item.id}`}
                                            className="font-medium text-primary hover:underline"
                                        >
                                            {item.filename}
                                        </Link>
                                    </Td>
                                    <Td className="capitalize">{item.kind}</Td>
                                    <Td>
                                        <Badge variant={statusVariant[item.status]}>{item.status}</Badge>
                                    </Td>
                                    <Td className="tabular-nums">{item.total_rows}</Td>
                                    <Td>{formatDateTime(item.created_at)}</Td>
                                </tr>
                            ))}
                        </tbody>
                    </Table>
                </section>
            ) : null}
        </AppLayout>
    );
}
