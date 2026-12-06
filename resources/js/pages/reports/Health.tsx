import { Form } from '@inertiajs/react';
import { Activity, Database, HardDrive, Mail, RotateCcw, Timer } from 'lucide-react';
import type { ReactNode } from 'react';

import { Badge } from '@/components/ui/badge';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface Health {
    queue: {
        connection: string;
        queue: string;
        pending?: number | null;
        delayed?: number;
        reserved?: number;
        oldest_pending?: string | null;
        error?: string;
    };
    failed_jobs: { id: number; job_id: string; queue: string; job: string | null; error: string; failed_at: string }[];
    failed_job_count: number;
    scheduler_last_run: string | null;
    storage: {
        default_disk: string;
        course_media_bytes: number;
        organization_asset_bytes: number;
        backup_bytes: number;
    };
    mail: { mailer: string; failed_last_day: number; status: 'ok' | 'degraded' };
    database_bytes: number | null;
}

function megabytes(bytes: number | null | undefined) {
    if (!bytes) return '0 MB';
    return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

function minutesSince(value: string | null) {
    if (!value) return null;
    return Math.round((Date.now() - new Date(value).getTime()) / 60000);
}

function Tile({
    icon,
    title,
    status,
    children,
}: {
    icon: ReactNode;
    title: string;
    status: ReactNode;
    children: ReactNode;
}) {
    return (
        <Card>
            <CardHeader className="flex-row items-center justify-between pb-2">
                <CardTitle className="flex items-center gap-2 text-base">
                    {icon} {title}
                </CardTitle>
                {status}
            </CardHeader>
            <CardContent className="text-sm text-muted-foreground">{children}</CardContent>
        </Card>
    );
}

export default function SiteHealth({ health }: { health: Health }) {
    const schedulerAge = minutesSince(health.scheduler_last_run);
    const schedulerOk = schedulerAge !== null && schedulerAge <= 10;
    const queueOk = !health.queue.error && (health.queue.pending ?? 0) < 1000;

    return (
        <AppLayout title="Site health">
            <PageHeader
                eyebrow="Site admin"
                title="Health"
                description="Background work, storage and mail at a glance."
                actions={
                    <LinkButton href="/dashboard/admin/logs?live=1" variant="outline">
                        Live logs
                    </LinkButton>
                }
            />
            <div className="mb-8 grid gap-4 md:grid-cols-2 xl:grid-cols-3">
                <Tile
                    icon={<Activity className="h-4 w-4" aria-hidden="true" />}
                    title="Queue"
                    status={<Badge variant={queueOk ? 'success' : 'warning'}>{queueOk ? 'OK' : 'Check'}</Badge>}
                >
                    <p>
                        {health.queue.connection} / {health.queue.queue}
                    </p>
                    {health.queue.error ? (
                        <p className="text-destructive">{health.queue.error}</p>
                    ) : (
                        <p className="tabular-nums">
                            {health.queue.pending ?? 'n/a'} waiting · {health.queue.delayed ?? 0} delayed ·{' '}
                            {health.queue.reserved ?? 0} running
                        </p>
                    )}
                    {health.queue.oldest_pending ? (
                        <p>Oldest waiting since {formatDateTime(health.queue.oldest_pending)}</p>
                    ) : null}
                </Tile>
                <Tile
                    icon={<Timer className="h-4 w-4" aria-hidden="true" />}
                    title="Scheduler"
                    status={
                        <Badge variant={schedulerOk ? 'success' : 'destructive'}>
                            {schedulerOk ? 'Running' : 'Not seen'}
                        </Badge>
                    }
                >
                    {health.scheduler_last_run ? (
                        <p>Last task finished {formatDateTime(health.scheduler_last_run)}</p>
                    ) : (
                        <p>
                            No scheduled task has finished recently. Is `schedule:work` (or cron `schedule:run`)
                            running?
                        </p>
                    )}
                </Tile>
                <Tile
                    icon={<Mail className="h-4 w-4" aria-hidden="true" />}
                    title="Mail"
                    status={
                        <Badge variant={health.mail.status === 'ok' ? 'success' : 'warning'}>
                            {health.mail.status}
                        </Badge>
                    }
                >
                    <p>Mailer: {health.mail.mailer}</p>
                    <p>{health.mail.failed_last_day} failed in the last day</p>
                </Tile>
                <Tile
                    icon={<HardDrive className="h-4 w-4" aria-hidden="true" />}
                    title="Storage"
                    status={<Badge variant="outline">{health.storage.default_disk}</Badge>}
                >
                    <p>Course media {megabytes(health.storage.course_media_bytes)}</p>
                    <p>Organisation assets {megabytes(health.storage.organization_asset_bytes)}</p>
                    <p>Backups {megabytes(health.storage.backup_bytes)}</p>
                </Tile>
                <Tile
                    icon={<Database className="h-4 w-4" aria-hidden="true" />}
                    title="Database"
                    status={<Badge variant="outline">Postgres</Badge>}
                >
                    <p>{megabytes(health.database_bytes)} on disk</p>
                </Tile>
            </div>

            <section aria-labelledby="failed-jobs">
                <h2 id="failed-jobs" className="mb-3 font-semibold">
                    Failed jobs{' '}
                    <Badge variant={health.failed_job_count ? 'destructive' : 'success'}>
                        {health.failed_job_count}
                    </Badge>
                </h2>
                <Table>
                    <thead>
                        <tr>
                            <Th>Failed</Th>
                            <Th>Job</Th>
                            <Th>Error</Th>
                            <Th>
                                <span className="sr-only">Retry</span>
                            </Th>
                        </tr>
                    </thead>
                    <tbody>
                        {health.failed_jobs.length === 0 ? (
                            <tr>
                                <Td colSpan={4} className="text-muted-foreground">
                                    No failed jobs.
                                </Td>
                            </tr>
                        ) : null}
                        {health.failed_jobs.map((job) => (
                            <tr key={job.id}>
                                <Td className="whitespace-nowrap">{formatDateTime(job.failed_at)}</Td>
                                <Td className="font-mono text-xs">
                                    {job.job ?? job.job_id}
                                    <span className="block text-muted-foreground">{job.queue}</span>
                                </Td>
                                <Td className="max-w-md text-xs break-words text-muted-foreground">{job.error}</Td>
                                <Td>
                                    <Form action={`/dashboard/admin/health/failed-jobs/${job.id}/retry`} method="post">
                                        <Button type="submit" variant="outline" size="sm">
                                            <RotateCcw className="h-4 w-4" aria-hidden="true" /> Retry
                                        </Button>
                                    </Form>
                                </Td>
                            </tr>
                        ))}
                    </tbody>
                </Table>
            </section>
        </AppLayout>
    );
}
