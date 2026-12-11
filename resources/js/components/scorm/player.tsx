import { useCallback, useEffect, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';

export interface Launch {
    token: string;
    sequence: number;
    expires_at: string;
    content_url: string;
    commit_url: string;
}

interface Commit {
    sequence: number;
    cmi: Record<string, string>;
    finish: boolean;
}

export function xsrfToken() {
    const match = document.cookie.split('; ').find((cookie) => cookie.startsWith('XSRF-TOKEN='));
    return match ? decodeURIComponent(match.slice('XSRF-TOKEN='.length)) : '';
}

/**
 * Hosts package content in an opaque-origin sandbox. The in-frame `window.API` adapter posts
 * snapshots here; this parent is the only code with app credentials and forwards them to the server.
 */
export function ScormPlayer({ launch, title }: { launch: Launch; title: string }) {
    const frame = useRef<HTMLIFrameElement>(null);
    const pending = useRef<Commit | null>(null);
    const saving = useRef(false);
    const dirty = useRef(false);
    const latest = useRef(launch.sequence);
    const [status, setStatus] = useState('Ready. Progress saves when the activity commits and every 30 seconds.');
    const [savedSequence, setSavedSequence] = useState(launch.sequence);
    const [failed, setFailed] = useState(false);
    const [expired, setExpired] = useState(false);

    const notify = useCallback(
        (ok: boolean) =>
            frame.current?.contentWindow?.postMessage({ type: 'athenemy:scorm:saved', channel: launch.token, ok }, '*'),
        [launch.token],
    );

    const postCommit = useCallback(
        (payload: Commit) =>
            fetch(launch.commit_url, {
                method: 'POST',
                credentials: 'same-origin',
                keepalive: true,
                headers: {
                    'Content-Type': 'application/json',
                    Accept: 'application/json',
                    'X-XSRF-TOKEN': xsrfToken(),
                },
                body: JSON.stringify(payload),
            }),
        [launch.commit_url],
    );

    const flush = useCallback(async () => {
        if (saving.current || !pending.current) return;
        saving.current = true;
        setFailed(false);

        while (pending.current) {
            const payload = pending.current;
            pending.current = null;
            setStatus('Saving progress…');

            try {
                const response = await postCommit(payload);
                const result = (await response.json().catch(() => ({}))) as { message?: string };

                if (response.status === 410 || response.status === 404) {
                    setExpired(true);
                    throw new Error(result.message ?? 'This session has ended. Relaunch to keep saving progress.');
                }
                if (!response.ok && response.status !== 409) {
                    throw new Error(result.message ?? 'Progress could not be saved.');
                }

                notify(true);
                setSavedSequence(payload.sequence);
                if (pending.current) continue;
                setStatus(
                    dirty.current
                        ? 'Unsaved progress. Keep this page open until it is saved.'
                        : payload.finish
                          ? 'Progress saved. You can return to your course.'
                          : 'Progress saved',
                );
            } catch (error) {
                if (!pending.current) pending.current = payload;
                setFailed(true);
                setStatus(
                    error instanceof Error ? error.message : 'Progress could not be saved. Retry before leaving.',
                );
                notify(false);
                break;
            }
        }

        saving.current = false;
    }, [notify, postCommit]);

    useEffect(() => {
        function receive(event: MessageEvent) {
            const data = event.data as {
                type?: string;
                channel?: string;
                sequence?: number;
                cmi?: Record<string, string>;
                finish?: boolean;
            };
            if (
                event.source !== frame.current?.contentWindow ||
                event.origin !== 'null' ||
                !data ||
                data.channel !== launch.token
            )
                return;

            if (data.type === 'athenemy:scorm:dirty') {
                dirty.current = true;
                setStatus('Unsaved progress. Keep this page open until it is saved.');
                return;
            }
            if (data.type !== 'athenemy:scorm:commit' || typeof data.sequence !== 'number' || !data.cmi) return;
            if (data.sequence <= latest.current) return;

            latest.current = data.sequence;
            pending.current = { sequence: data.sequence, cmi: data.cmi, finish: Boolean(data.finish) };
            dirty.current = false;
            setStatus('Saving progress…');
            void flush();
        }

        function protect(event: BeforeUnloadEvent) {
            if (dirty.current || pending.current || saving.current) event.preventDefault();
        }

        function flushPending() {
            const payload = pending.current;
            if (!payload) return;
            pending.current = null;
            void postCommit(payload).catch(() => {});
        }

        window.addEventListener('message', receive);
        window.addEventListener('beforeunload', protect);
        window.addEventListener('pagehide', flushPending);
        return () => {
            window.removeEventListener('message', receive);
            window.removeEventListener('beforeunload', protect);
            window.removeEventListener('pagehide', flushPending);
        };
    }, [flush, launch.token, postCommit]);

    return (
        <div className="grid gap-3">
            <div className="flex flex-wrap items-center gap-3 rounded-md border bg-card p-3">
                <p role="status" aria-live="polite" data-saved-sequence={savedSequence} className="flex-1 text-sm">
                    {status}
                </p>
                {failed && !expired ? (
                    <Button size="sm" variant="outline" onClick={() => void flush()}>
                        Retry save
                    </Button>
                ) : null}
                {expired ? (
                    <Button size="sm" variant="outline" onClick={() => window.location.reload()}>
                        Relaunch
                    </Button>
                ) : null}
            </div>
            <iframe
                ref={frame}
                src={launch.content_url}
                title={title}
                sandbox="allow-scripts allow-forms"
                referrerPolicy="no-referrer"
                className="h-[70vh] min-h-96 w-full rounded-md border bg-white"
            />
            <p className="text-xs text-muted-foreground">
                Wait for “Progress saved” before leaving. Opening this activity in another tab replaces this session.
            </p>
        </div>
    );
}
