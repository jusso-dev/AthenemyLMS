import { usePoll } from '@inertiajs/react';

import { Badge } from '@/components/ui/badge';
import { LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { PageHeader, Stat } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

import { type CourseBackup, backupStatus } from './Index';

interface Report {
    sections?: number;
    lessons?: number;
    assessments?: number;
    files?: number;
    users_matched?: number;
    users_created?: number;
    enrollments?: number;
    submissions?: number;
    skipped?: string[];
}

interface Props {
    restore: CourseBackup & { report: Report };
    course: { id: number; title: string; slug: string } | null;
}

export default function RestoreStatus({ restore, course }: Props) {
    const running = restore.status === 'pending' || restore.status === 'running';
    usePoll(1500, { only: ['restore', 'course'] }, { autoStart: running });
    const report = restore.report;

    return (
        <AppLayout title="Restore status">
            <PageHeader
                eyebrow={restore.kind === 'moodle' ? 'Moodle import' : 'Restore'}
                title={restore.filename}
                actions={
                    course && restore.status === 'completed' ? (
                        <LinkButton href={`/dashboard/courses/${course.slug}/edit`}>Open {course.title}</LinkButton>
                    ) : null
                }
            />
            <p className="mb-6 flex items-center gap-2 text-sm" aria-live="polite">
                Status: <Badge variant={backupStatus[restore.status]}>{restore.status}</Badge>
                {restore.error ? <span className="text-destructive">{restore.error}</span> : null}
            </p>
            {restore.status === 'completed' ? (
                <>
                    <div className="mb-6 grid gap-4 sm:grid-cols-4">
                        <Stat label="Sections" value={report.sections ?? 0} />
                        <Stat label="Lessons" value={report.lessons ?? 0} />
                        <Stat label="Assessments" value={report.assessments ?? 0} />
                        <Stat label="Files" value={report.files ?? 0} />
                    </div>
                    {(report.enrollments ?? 0) > 0 ? (
                        <div className="mb-6 grid gap-4 sm:grid-cols-3">
                            <Stat label="Enrolments" value={report.enrollments ?? 0} />
                            <Stat label="Learners matched by email" value={report.users_matched ?? 0} />
                            <Stat label="Learner accounts created" value={report.users_created ?? 0} />
                        </div>
                    ) : null}
                    {report.skipped && report.skipped.length > 0 ? (
                        <Card>
                            <CardHeader>
                                <CardTitle>Not imported</CardTitle>
                            </CardHeader>
                            <CardContent>
                                <ul aria-label="Skipped items" className="grid list-disc gap-1 ps-5 text-sm">
                                    {report.skipped.map((note) => (
                                        <li key={note}>{note}</li>
                                    ))}
                                </ul>
                            </CardContent>
                        </Card>
                    ) : null}
                </>
            ) : null}
        </AppLayout>
    );
}
