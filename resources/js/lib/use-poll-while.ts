import { usePoll } from '@inertiajs/react';
import { useEffect } from 'react';

type ReloadOptions = Parameters<typeof usePoll>[1];

/**
 * Polls while `active` is true. Inertia's `usePoll` only reads `autoStart` when it mounts, so a
 * page that turns busy later (a job was just queued) would otherwise never start polling.
 */
export function usePollWhile(active: boolean, interval: number, options: ReloadOptions, keepAlive = false) {
    const { start, stop } = usePoll(interval, options, { autoStart: false, keepAlive });

    useEffect(() => {
        if (active) start();
        else stop();
    }, [active, start, stop]);
}
