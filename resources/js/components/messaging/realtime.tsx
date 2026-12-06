import { router, usePage, usePoll } from '@inertiajs/react';
import { configureEcho, echo, echoIsConfigured } from '@laravel/echo-react';
import { useEffect } from 'react';

import type { SharedProps } from '@/types';

const SHARED = ['unread_messages', 'conversations', 'messages'];

/** Live new-message refresh: Reverb over WebSockets when the server has it, polling otherwise. */
export function MessageRealtime({ poll = false }: { poll?: boolean }) {
    const { auth, realtime } = usePage<SharedProps>().props;
    const userId = auth.user?.id;

    useEffect(() => {
        if (!realtime || !userId) return;
        if (!echoIsConfigured()) {
            configureEcho({
                broadcaster: 'reverb',
                key: realtime.key,
                wsHost: realtime.host,
                wsPort: realtime.port,
                wssPort: realtime.port,
                forceTLS: realtime.scheme === 'https',
                enabledTransports: ['ws', 'wss'],
                namespace: false,
            });
        }
        const channel = echo().private(`users.${userId}`);
        channel.listen('.message.sent', () => router.reload({ only: SHARED }));

        return () => {
            channel.stopListening('.message.sent');
        };
    }, [realtime, userId]);

    usePoll(poll ? 4000 : 30000, { only: SHARED }, { autoStart: !realtime && Boolean(userId), keepAlive: false });

    return null;
}
