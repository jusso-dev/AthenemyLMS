import { Form } from '@inertiajs/react';
import { Archive, Download } from 'lucide-react';

import { Badge } from '@/components/ui/badge';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/form';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { usePollWhile } from '@/lib/use-poll-while';
import { formatDateTime } from '@/lib/utils';

export interface CourseBackup {
    id: number;
    kind: 'backup' | 'restore' | 'moodle';
    status: 'pending' | 'running' | 'completed' | 'failed';
    include_user_data: boolean;
    filename: string;
    size_bytes: number | null;
    report: Record<string, unknown>;
    error: string | null;
    created_at: string;
}

export const backupStatus = {
    pending: 'outline',
    running: 'warning',
    completed: 'success',
    failed: 'destructive',
} as const;

interface Props {
    course: { id: number; title: string; slug: string };
    backups: CourseBackup[];
    format: string;
}

function size(bytes: number | null) {
    if (!bytes) return '—';
    return bytes > 1024 * 1024 ? `${(bytes / 1024 / 1024).toFixed(1)} MB` : `${Math.ceil(bytes / 1024)} KB`;
}

export default function BackupsIndex({ course, backups, format }: Props) {
    usePollWhile(
        backups.some((backup) => backup.status === 'pending' || backup.status === 'running'),
        2000,
        { only: ['backups'] },
    );

    return (
        <AppLayout title={`Backups — ${course.title}`}>
            <PageHeader
                eyebrow={course.title}
                title="Backups"
                description={`Download a complete, versioned copy of this course (${format}) to restore here or on another Athenemy.`}
                actions={
                    <LinkButton href="/dashboard/restores" variant="outline">
                        Restore a backup
                    </LinkButton>
                }
            />
            <Card className="mb-6">
                <CardHeader>
                    <CardTitle>New backup</CardTitle>
                    <CardDescription>
                        Includes sections, lessons, files, assessments and questions. User data adds enrolments,
                        progress, submissions and grades, matched by email on restore.
                    </CardDescription>
                </CardHeader>
                <CardContent>
                    <Form
                        action={`/dashboard/courses/${course.slug}/backups`}
                        method="post"
                        className="flex flex-wrap items-center gap-4"
                    >
                        {({ processing }) => (
                            <>
                                <Checkbox name="include_user_data" value="1" label="Include user data" />
                                <Button type="submit" disabled={processing}>
                                    <Archive className="h-4 w-4" aria-hidden="true" /> Back up course
                                </Button>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>
            {backups.length === 0 ? (
                <EmptyState title="No backups yet" description="Backups you make appear here for download." />
            ) : (
                <Table>
                    <thead>
                        <tr>
                            <Th>Created</Th>
                            <Th>Status</Th>
                            <Th>User data</Th>
                            <Th>Size</Th>
                            <Th>
                                <span className="sr-only">Download</span>
                            </Th>
                        </tr>
                    </thead>
                    <tbody>
                        {backups.map((backup) => (
                            <tr key={backup.id}>
                                <Td>{formatDateTime(backup.created_at)}</Td>
                                <Td>
                                    <Badge variant={backupStatus[backup.status]}>{backup.status}</Badge>
                                    {backup.error ? (
                                        <p className="mt-1 text-xs text-destructive">{backup.error}</p>
                                    ) : null}
                                </Td>
                                <Td>{backup.include_user_data ? 'Yes' : 'No'}</Td>
                                <Td className="tabular-nums">{size(backup.size_bytes)}</Td>
                                <Td>
                                    {backup.status === 'completed' ? (
                                        <a
                                            href={`/dashboard/backups/${backup.id}/download`}
                                            className="inline-flex items-center gap-1.5 text-sm text-primary hover:underline"
                                        >
                                            <Download className="h-4 w-4" aria-hidden="true" /> Download
                                            <span className="sr-only">
                                                {' '}
                                                backup from {formatDateTime(backup.created_at)}
                                            </span>
                                        </a>
                                    ) : null}
                                </Td>
                            </tr>
                        ))}
                    </tbody>
                </Table>
            )}
        </AppLayout>
    );
}
