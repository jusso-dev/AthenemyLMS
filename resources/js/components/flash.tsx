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
            className="mb-4 flex items-start gap-3 rounded-md border border-emerald-300 bg-emerald-50 px-4 py-3 text-sm text-emerald-900 dark:border-emerald-800 dark:bg-emerald-950 dark:text-emerald-100"
        >
            <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0" aria-hidden="true" />
            <span className="flex-1">{toast}</span>
            <button type="button" onClick={() => setVisible(false)} aria-label="Dismiss">
                <X className="h-4 w-4" />
            </button>
        </div>
    );
}
