import { Link } from '@inertiajs/react';
import { CalendarDays, ChevronLeft, ChevronRight, Copy } from 'lucide-react';
import { useState } from 'react';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { EmptyState, PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { cn } from '@/lib/utils';

type Kind = 'live_session' | 'assessment_due' | 'enrollment_due';

interface Item {
    kind: Kind;
    id: number;
    title: string;
    starts_at: string;
    ends_at: string;
    course_title: string;
    course_slug: string;
    url: string | null;
}

interface Props {
    month: string;
    previous_month: string;
    next_month: string;
    today: string;
    items: Item[];
    feed_url: string;
}

const kindLabel: Record<Kind, string> = {
    live_session: 'Live session',
    assessment_due: 'Assessment due',
    enrollment_due: 'Course due',
};
const kindVariant: Record<Kind, 'default' | 'warning' | 'destructive'> = {
    live_session: 'default',
    assessment_due: 'warning',
    enrollment_due: 'destructive',
};
const weekdays = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];

function localDay(value: string) {
    const date = new Date(value);
    return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`;
}

export default function Calendar({ month, previous_month, next_month, today, items, feed_url }: Props) {
    const [view, setView] = useState<'month' | 'agenda'>('month');
    const [copied, setCopied] = useState(false);
    const [year, monthIndex] = month.split('-').map(Number);
    const first = new Date(year, monthIndex - 1, 1);
    const title = first.toLocaleDateString(undefined, { month: 'long', year: 'numeric' });
    const daysInMonth = new Date(year, monthIndex, 0).getDate();
    const leading = (first.getDay() + 6) % 7;
    const cells = Array.from({ length: Math.ceil((leading + daysInMonth) / 7) * 7 }, (_, index) => {
        const day = index - leading + 1;
        return day >= 1 && day <= daysInMonth ? day : null;
    });
    const byDay = new Map<string, Item[]>();
    for (const item of items) {
        const key = localDay(item.starts_at);
        byDay.set(key, [...(byDay.get(key) ?? []), item]);
    }

    return (
        <AppLayout title="Calendar">
            <PageHeader
                eyebrow="Learn"
                title="Calendar"
                description="Live sessions, assessment deadlines, and course due dates."
                actions={
                    <Button
                        variant="outline"
                        onClick={() => {
                            void navigator.clipboard.writeText(feed_url).then(() => setCopied(true));
                        }}
                    >
                        <Copy className="h-4 w-4" aria-hidden="true" />{' '}
                        {copied ? 'Feed URL copied' : 'Copy calendar feed (ICS)'}
                    </Button>
                }
            />

            <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
                <div className="flex items-center gap-2">
                    <Link
                        href={`/dashboard/calendar?month=${previous_month}`}
                        className="rounded-md border bg-card p-2 hover:bg-muted"
                        aria-label="Previous month"
                    >
                        <ChevronLeft className="h-4 w-4" />
                    </Link>
                    <h2 className="min-w-40 text-center text-lg font-semibold" aria-live="polite">
                        {title}
                    </h2>
                    <Link
                        href={`/dashboard/calendar?month=${next_month}`}
                        className="rounded-md border bg-card p-2 hover:bg-muted"
                        aria-label="Next month"
                    >
                        <ChevronRight className="h-4 w-4" />
                    </Link>
                    <Link href="/dashboard/calendar" className="ml-2 text-sm text-primary hover:underline">
                        Today
                    </Link>
                </div>
                <div role="group" aria-label="View" className="flex gap-1">
                    {(['month', 'agenda'] as const).map((option) => (
                        <Button
                            key={option}
                            size="sm"
                            variant={view === option ? 'default' : 'outline'}
                            aria-pressed={view === option}
                            onClick={() => setView(option)}
                        >
                            {option === 'month' ? 'Month' : 'Agenda'}
                        </Button>
                    ))}
                </div>
            </div>

            {view === 'month' ? (
                <div className="overflow-x-auto rounded-lg border bg-card">
                    <table className="w-full min-w-[42rem] table-fixed text-sm">
                        <caption className="sr-only">{title}</caption>
                        <thead>
                            <tr>
                                {weekdays.map((day) => (
                                    <th
                                        key={day}
                                        scope="col"
                                        className="border-b bg-muted/50 px-2 py-2 text-left font-medium text-muted-foreground"
                                    >
                                        {day}
                                    </th>
                                ))}
                            </tr>
                        </thead>
                        <tbody>
                            {Array.from({ length: cells.length / 7 }, (_, week) => (
                                <tr key={week}>
                                    {cells.slice(week * 7, week * 7 + 7).map((day, index) => {
                                        const key = day ? `${month}-${String(day).padStart(2, '0')}` : null;
                                        const entries = key ? (byDay.get(key) ?? []) : [];
                                        return (
                                            <td
                                                key={index}
                                                className={cn(
                                                    'h-28 border-b border-l p-1.5 align-top',
                                                    !day && 'bg-muted/30',
                                                )}
                                            >
                                                {day ? (
                                                    <>
                                                        <div
                                                            className={cn(
                                                                'mb-1 inline-flex h-6 w-6 items-center justify-center rounded-full text-xs',
                                                                key === today && 'bg-gold font-semibold text-navy',
                                                            )}
                                                            aria-current={key === today ? 'date' : undefined}
                                                        >
                                                            {day}
                                                        </div>
                                                        <ul className="grid gap-1">
                                                            {entries.map((item) => (
                                                                <li key={`${item.kind}-${item.id}`}>
                                                                    <EventChip item={item} />
                                                                </li>
                                                            ))}
                                                        </ul>
                                                    </>
                                                ) : null}
                                            </td>
                                        );
                                    })}
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            ) : items.length === 0 ? (
                <EmptyState icon={<CalendarDays className="h-8 w-8" />} title="Nothing scheduled this month" />
            ) : (
                <ol className="divide-y rounded-lg border bg-card">
                    {items.map((item) => (
                        <li
                            key={`${item.kind}-${item.id}`}
                            className="flex flex-wrap items-center justify-between gap-3 p-4"
                        >
                            <div>
                                <div className="font-medium">{item.title}</div>
                                <div className="text-sm text-muted-foreground">
                                    {new Date(item.starts_at).toLocaleString(undefined, {
                                        dateStyle: 'full',
                                        timeStyle: 'short',
                                    })}{' '}
                                    · {item.course_title}
                                </div>
                            </div>
                            <div className="flex items-center gap-3">
                                <Badge variant={kindVariant[item.kind]}>{kindLabel[item.kind]}</Badge>
                                <ItemLink item={item} />
                            </div>
                        </li>
                    ))}
                </ol>
            )}
        </AppLayout>
    );
}

function ItemLink({ item }: { item: Item }) {
    if (item.kind === 'live_session') {
        return (
            <Link href={`/learn/${item.course_slug}/live-sessions`} className="text-sm text-primary hover:underline">
                Details<span className="sr-only"> for {item.title}</span>
            </Link>
        );
    }
    return (
        <Link href={`/learn/${item.course_slug}`} className="text-sm text-primary hover:underline">
            Open course<span className="sr-only"> {item.course_title}</span>
        </Link>
    );
}

function EventChip({ item }: { item: Item }) {
    const time = new Date(item.starts_at).toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' });
    const href =
        item.kind === 'live_session' ? `/learn/${item.course_slug}/live-sessions` : `/learn/${item.course_slug}`;
    return (
        <Link
            href={href}
            className={cn(
                'block truncate rounded px-1.5 py-0.5 text-xs',
                item.kind === 'live_session' && 'bg-primary/10 text-primary',
                item.kind === 'assessment_due' && 'bg-amber-100 text-amber-900 dark:bg-amber-950 dark:text-amber-200',
                item.kind === 'enrollment_due' && 'bg-red-100 text-red-800 dark:bg-red-950 dark:text-red-200',
            )}
            title={`${kindLabel[item.kind]}: ${item.title} (${item.course_title})`}
        >
            <span className="sr-only">{kindLabel[item.kind]}: </span>
            {time} {item.title}
        </Link>
    );
}
