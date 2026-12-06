import { useState } from 'react';

import { ScormPlayer, xsrfToken, type Launch } from '@/components/scorm/player';
import { CourseLearnTabs, type CourseRef } from '@/components/social/course-tabs';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

interface Props {
    course: CourseRef;
    package: { id: number; title: string; launch_path: string | null };
    attempt: {
        completion_status: string;
        score_raw: number | null;
        total_time_seconds: number;
        lesson_location: string | null;
    } | null;
    launch_url: string;
}

function duration(seconds: number) {
    const minutes = Math.round(seconds / 60);
    return minutes < 60 ? `${minutes} min` : `${Math.floor(minutes / 60)} h ${minutes % 60} min`;
}

export default function Player({ course, package: item, attempt, launch_url }: Props) {
    const [launch, setLaunch] = useState<Launch | null>(null);
    const [starting, setStarting] = useState(false);
    const [error, setError] = useState<string | null>(null);

    async function start() {
        setStarting(true);
        setError(null);
        try {
            const response = await fetch(launch_url, {
                method: 'POST',
                credentials: 'same-origin',
                headers: { Accept: 'application/json', 'X-XSRF-TOKEN': xsrfToken() },
            });
            if (!response.ok) throw new Error('The activity could not start. Reload and try again.');
            setLaunch((await response.json()) as Launch);
        } catch (failure) {
            setError(failure instanceof Error ? failure.message : 'The activity could not start.');
        } finally {
            setStarting(false);
        }
    }

    return (
        <AppLayout title={item.title}>
            <PageHeader eyebrow={course.title} title={item.title} />
            <CourseLearnTabs course={course} />

            {launch ? (
                <ScormPlayer launch={launch} title={item.title} />
            ) : (
                <div className="grid max-w-xl gap-4 rounded-lg border bg-card p-6">
                    {attempt ? (
                        <div className="flex flex-wrap items-center gap-3 text-sm">
                            <Badge
                                variant={
                                    ['completed', 'passed'].includes(attempt.completion_status) ? 'success' : 'warning'
                                }
                                className="capitalize"
                            >
                                {attempt.completion_status}
                            </Badge>
                            {attempt.score_raw !== null ? <span>Score {attempt.score_raw}</span> : null}
                            <span className="text-muted-foreground">
                                Time spent {duration(attempt.total_time_seconds)}
                            </span>
                        </div>
                    ) : (
                        <p className="text-sm text-muted-foreground">You haven't started this activity yet.</p>
                    )}
                    <div>
                        <Button onClick={() => void start()} disabled={starting}>
                            {starting ? 'Starting…' : attempt ? 'Resume activity' : 'Start activity'}
                        </Button>
                    </div>
                    {error ? (
                        <p role="alert" className="text-sm text-destructive">
                            {error}
                        </p>
                    ) : null}
                </div>
            )}
        </AppLayout>
    );
}
