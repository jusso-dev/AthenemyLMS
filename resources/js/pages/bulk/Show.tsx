import { usePoll } from '@inertiajs/react';

import { Badge } from '@/components/ui/badge';
import { LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { PageHeader, Progress, Stat } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime, percent } from '@/lib/utils';

import { type BulkImport, statusVariant } from './Index';

export default function BulkShow({ import: bulk }: { import: BulkImport }) {
    const running = bulk.status === 'queued' || bulk.status === 'running';
    usePoll(1500, { only: ['import'] }, { autoStart: running });
    const done = percent(bulk.processed_rows, Math.max(bulk.total_rows, 1));

    return (
        <AppLayout title={`Import: ${bulk.filename}`}>
            <PageHeader
                eyebrow="Bulk import"
                title={bulk.filename}
                description={bulk.finished_at ? `Finished ${formatDateTime(bulk.finished_at)}.` : undefined}
                actions={
                    <LinkButton href="/dashboard/admin/imports" variant="outline">
                        New import
                    </LinkButton>
                }
            />
            <Card className="mb-6">
                <CardContent className="flex flex-col gap-3 p-5">
                    <div className="flex items-center justify-between gap-2">
                        <span className="font-medium">Progress</span>
                        <Badge variant={statusVariant[bulk.status]}>{bulk.status}</Badge>
                    </div>
                    <Progress value={bulk.status === 'completed' ? 100 : done} label="Import progress" />
                    <p className="text-sm text-muted-foreground tabular-nums" aria-live="polite">
                        {bulk.processed_rows} of {bulk.total_rows} rows processed
                    </p>
                </CardContent>
            </Card>
            <div className="mb-6 grid gap-4 sm:grid-cols-3">
                <Stat label="Created" value={bulk.created_count} />
                <Stat label="Updated" value={bulk.updated_count} />
                <Stat label="Skipped with errors" value={bulk.error_count} />
            </div>
            {bulk.errors.length > 0 ? (
                <Card>
                    <CardHeader>
                        <CardTitle>Row errors</CardTitle>
                    </CardHeader>
                    <CardContent>
                        <ul className="grid gap-1 text-sm">
                            {bulk.errors.map((error) => (
                                <li key={`${error.row}-${error.message}`}>
                                    <span className="font-medium">Row {error.row}:</span> {error.message}
                                </li>
                            ))}
                        </ul>
                    </CardContent>
                </Card>
            ) : null}
        </AppLayout>
    );
}
