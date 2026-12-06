import { usePage } from '@inertiajs/react';
import { CheckCircle2, X } from 'lucide-react';
import { useEffect, useState } from 'react';

import type { SharedProps } from '@/types';

export function FlashMessage() {
    const page = usePage<SharedProps>();
    const flash = page.flash as Record<string, unknown> | undefined;
    const toast = typeof flash?.toast === 'string' ? flash.toast : page.props.status;
    const [visible, setVisible] = useState(Boolean(toast));

    useEffect(() => setVisible(Boolean(toast)), [toast, page.url]);

    if (!toast || !visible) return null;

    return (
        <div
            role="status"
            className="mb-6 flex items-start gap-3 rounded-md border border-success/25 bg-success-soft px-4 py-3 text-sm text-foreground"
        >
            <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-success" aria-hidden="true" />
            <span className="flex-1">{toast}</span>
            <button
                type="button"
                onClick={() => setVisible(false)}
                aria-label="Dismiss"
                className="rounded p-0.5 text-muted-foreground hover:text-foreground"
            >
                <X className="h-4 w-4" />
            </button>
        </div>
    );
}
