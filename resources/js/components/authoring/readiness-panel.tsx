import { AlertTriangle, CheckCircle2, XCircle } from 'lucide-react';

import { Progress } from '@/components/ui/misc';
import { cn } from '@/lib/utils';

import type { Readiness } from './types';

const icons = {
    complete: { icon: CheckCircle2, className: 'text-emerald-600', label: 'Done' },
    warning: { icon: AlertTriangle, className: 'text-amber-600', label: 'Recommended' },
    blocked: { icon: XCircle, className: 'text-destructive', label: 'Required' },
} as const;

export function ReadinessPanel({ readiness, compact = false }: { readiness: Readiness; compact?: boolean }) {
    return (
        <div className="grid gap-3">
            <div className="flex items-center gap-3">
                <Progress value={readiness.score} label="Publish readiness" />
                <span className="text-sm font-medium tabular-nums">{readiness.score}%</span>
            </div>
            <ul className="grid gap-2">
                {readiness.checks
                    .filter((check) => !compact || check.status !== 'complete')
                    .map((check) => {
                        const meta = icons[check.status];
                        return (
                            <li key={check.id} className="flex items-start gap-2 text-sm">
                                <meta.icon
                                    className={cn('mt-0.5 h-4 w-4 shrink-0', meta.className)}
                                    aria-hidden="true"
                                />
                                <div>
                                    <span className="font-medium">{check.label}</span>{' '}
                                    <span className="sr-only">({meta.label})</span>
                                    <span className="text-muted-foreground">— {check.message}</span>
                                </div>
                            </li>
                        );
                    })}
            </ul>
        </div>
    );
}
