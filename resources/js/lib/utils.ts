import { clsx, type ClassValue } from 'clsx';
import { twMerge } from 'tailwind-merge';

export function cn(...inputs: ClassValue[]) {
    return twMerge(clsx(inputs));
}

export function formatMoney(cents: number, currency = 'usd') {
    return new Intl.NumberFormat(undefined, { style: 'currency', currency: currency.toUpperCase() }).format(
        cents / 100,
    );
}

export function formatDate(value: string | null | undefined, options?: Intl.DateTimeFormatOptions) {
    if (!value) return '—';
    return new Date(value).toLocaleDateString(
        undefined,
        options ?? { year: 'numeric', month: 'short', day: 'numeric' },
    );
}

export function formatDateTime(value: string | null | undefined) {
    if (!value) return '—';
    return new Date(value).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' });
}

export function percent(part: number, total: number) {
    if (total <= 0) return 0;
    return Math.round((part / total) * 100);
}
