import { Form } from '@inertiajs/react';
import { AlertTriangle, CheckCircle2 } from 'lucide-react';

import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { PageHeader, Stat, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

import type { BulkImport } from './Index';

interface Props {
    import: BulkImport;
    kind: BulkImport['kind'];
    preview: {
        total: number;
        creates: number;
        updates: number;
        rows: { row: number; action: 'create' | 'update'; summary: string }[];
        errors: { row: number; message: string }[];
    };
}

export default function BulkPreview({ import: bulk, kind, preview }: Props) {
    const valid = preview.creates + preview.updates;

    return (
        <AppLayout title="Import preview">
            <PageHeader
                eyebrow="Bulk import · dry run"
                title={`Preview: ${bulk.filename}`}
                description="This is what committing will do. Rows with errors are skipped; fix them and upload again if you need them."
                actions={
                    <>
                        <LinkButton href="/dashboard/admin/imports" variant="outline">
                            Start over
                        </LinkButton>
                        <Form action={`/dashboard/admin/imports/${bulk.id}`} method="put">
                            {({ processing }) => (
                                <Button type="submit" disabled={processing || valid === 0}>
                                    <CheckCircle2 className="h-4 w-4" aria-hidden="true" />
                                    {processing ? 'Importing…' : `Commit ${valid} ${valid === 1 ? 'row' : 'rows'}`}
                                </Button>
                            )}
                        </Form>
                    </>
                }
            />
            <div className="mb-6 grid gap-4 sm:grid-cols-4">
                <Stat label="Rows" value={preview.total} />
                <Stat label="New" value={preview.creates} />
                <Stat label="Updated" value={preview.updates} />
                <Stat label="Errors" value={preview.errors.length} />
            </div>

            {preview.errors.length > 0 ? (
                <Card className="mb-6 border-destructive/40">
                    <CardHeader>
                        <CardTitle className="flex items-center gap-2 text-destructive">
                            <AlertTriangle className="h-4 w-4" aria-hidden="true" /> Row errors
                        </CardTitle>
                    </CardHeader>
                    <CardContent>
                        <ul aria-label="Row errors" className="grid gap-1 text-sm">
                            {preview.errors.map((error) => (
                                <li key={`${error.row}-${error.message}`}>
                                    <span className="font-medium">Row {error.row}:</span> {error.message}
                                </li>
                            ))}
                        </ul>
                    </CardContent>
                </Card>
            ) : null}

            <Table aria-label={`Planned ${kind} changes`}>
                <thead>
                    <tr>
                        <Th>Row</Th>
                        <Th>Action</Th>
                        <Th>Details</Th>
                    </tr>
                </thead>
                <tbody>
                    {preview.rows.slice(0, 500).map((row) => (
                        <tr key={row.row}>
                            <Td className="tabular-nums">{row.row}</Td>
                            <Td className="capitalize">{row.action}</Td>
                            <Td>{row.summary}</Td>
                        </tr>
                    ))}
                </tbody>
            </Table>
            {preview.rows.length > 500 ? (
                <p className="mt-2 text-sm text-muted-foreground">
                    Showing the first 500 of {preview.rows.length} rows.
                </p>
            ) : null}
        </AppLayout>
    );
}
