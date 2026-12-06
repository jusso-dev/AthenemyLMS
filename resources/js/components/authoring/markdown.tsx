import { useEffect, useState } from 'react';

import { cn } from '@/lib/utils';

export function xsrfToken(): string {
    const match = document.cookie.split('; ').find((cookie) => cookie.startsWith('XSRF-TOKEN='));
    return match ? decodeURIComponent(match.slice('XSRF-TOKEN='.length)) : '';
}

/**
 * Previews lesson Markdown with the server's renderer, the same one learners see, so tables,
 * task lists, footnotes, highlighted code, and sanitization match exactly. The HTML comes back
 * already sanitized by the server.
 */
export function Markdown({ source, endpoint, className }: { source: string; endpoint: string; className?: string }) {
    const [html, setHtml] = useState<string | null>(null);
    const [failed, setFailed] = useState(false);

    useEffect(() => {
        if (!source.trim()) {
            setHtml('');
            return;
        }

        const controller = new AbortController();
        const timer = window.setTimeout(async () => {
            try {
                const response = await fetch(endpoint, {
                    method: 'POST',
                    signal: controller.signal,
                    credentials: 'same-origin',
                    headers: {
                        Accept: 'application/json',
                        'Content-Type': 'application/json',
                        'X-XSRF-TOKEN': xsrfToken(),
                    },
                    body: JSON.stringify({ content: source }),
                });
                if (!response.ok) throw new Error(String(response.status));
                const data = (await response.json()) as { html: string };
                setHtml(data.html);
                setFailed(false);
            } catch (error) {
                if ((error as Error).name !== 'AbortError') setFailed(true);
            }
        }, 300);

        return () => {
            controller.abort();
            window.clearTimeout(timer);
        };
    }, [source, endpoint]);

    if (!source.trim()) {
        return <p className={cn('text-sm text-muted-foreground italic', className)}>Nothing to preview yet.</p>;
    }

    return (
        <div aria-busy={html === null} className={className}>
            {failed ? (
                <p role="status" className="mb-2 text-xs text-destructive">
                    Preview couldn’t refresh. Your text is still safe; keep editing.
                </p>
            ) : null}
            {html === null ? (
                <p className="text-sm text-muted-foreground">Rendering preview…</p>
            ) : (
                <div className="prose-lesson" dangerouslySetInnerHTML={{ __html: html }} />
            )}
        </div>
    );
}
