import { router } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import {
    ActivityShell,
    xsrfToken,
    type ActivityRef,
    type CourseRef,
    type Frame,
} from '@/components/collaboration/shell';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { useT } from '@/i18n';

interface Props {
    course: CourseRef;
    activity: ActivityRef;
    ready: boolean;
    attempt: { completed: boolean; score: number | null; success: boolean | null } | null;
    launch_url: string;
    frame: Frame;
}

interface Launch {
    token: string;
    player_url: string;
    statement_url: string;
}

export default function H5p({ course, activity, ready, attempt, launch_url, frame }: Props) {
    const t = useT();
    const [launch, setLaunch] = useState<Launch | null>(null);
    const [error, setError] = useState<string | null>(null);
    const [status, setStatus] = useState<string | null>(null);
    const frameRef = useRef<HTMLIFrameElement>(null);

    async function start() {
        setError(null);
        try {
            const response = await fetch(launch_url, {
                method: 'POST',
                credentials: 'same-origin',
                headers: { Accept: 'application/json', 'X-XSRF-TOKEN': xsrfToken() },
            });
            if (!response.ok) throw new Error(t('collaboration.h5p.start_failed'));
            setLaunch((await response.json()) as Launch);
        } catch (failure) {
            setError(failure instanceof Error ? failure.message : t('collaboration.h5p.start_failed'));
        }
    }

    useEffect(() => {
        if (!launch) return;
        const onMessage = (event: MessageEvent) => {
            if (event.source !== frameRef.current?.contentWindow) return;
            const data = event.data as { type?: string; channel?: string; statement?: unknown; message?: string };
            if (!data || data.channel !== launch.token) return;
            if (data.type === 'athenemy:h5p:error') {
                setError(t('collaboration.h5p.player_error'));
                return;
            }
            if (data.type !== 'athenemy:h5p:xapi') return;
            void fetch(launch.statement_url, {
                method: 'POST',
                credentials: 'same-origin',
                headers: {
                    Accept: 'application/json',
                    'Content-Type': 'application/json',
                    'X-XSRF-TOKEN': xsrfToken(),
                },
                body: JSON.stringify({ token: launch.token, statement: data.statement }),
            }).then(async (response) => {
                if (!response.ok) return;
                const body = (await response.json()) as { recorded: boolean };
                if (body.recorded) {
                    setStatus(t('collaboration.h5p.saved'));
                    router.reload({ only: ['attempt', 'frame'] });
                }
            });
        };
        window.addEventListener('message', onMessage);
        return () => window.removeEventListener('message', onMessage);
    }, [launch, t]);

    return (
        <ActivityShell
            course={course}
            activity={activity}
            frame={frame}
            actions={
                attempt?.score !== null && attempt?.score !== undefined ? (
                    <Badge variant={attempt.success === false ? 'warning' : 'success'}>
                        {t('collaboration.h5p.best_score', { score: attempt.score })}
                    </Badge>
                ) : null
            }
        >
            {!ready ? (
                <p className="rounded-md border bg-card p-4 text-sm text-muted-foreground">
                    {t('collaboration.h5p.not_ready')}
                </p>
            ) : launch ? (
                <div className="grid gap-2">
                    <iframe
                        ref={frameRef}
                        src={launch.player_url}
                        title={activity.title}
                        sandbox="allow-scripts"
                        className="min-h-[480px] w-full rounded-lg border bg-white"
                    />
                    <p role="status" className="text-xs text-muted-foreground">
                        {status}
                    </p>
                </div>
            ) : (
                <div className="grid max-w-xl gap-3 rounded-lg border bg-card p-6">
                    <p className="text-sm">
                        {attempt?.completed ? t('collaboration.h5p.completed_before') : t('collaboration.h5p.intro')}
                    </p>
                    <div>
                        <Button onClick={() => void start()}>
                            {attempt ? t('collaboration.h5p.again') : t('collaboration.h5p.start')}
                        </Button>
                    </div>
                </div>
            )}
            {error ? (
                <p role="alert" className="mt-2 text-sm text-destructive">
                    {error}
                </p>
            ) : null}
        </ActivityShell>
    );
}
