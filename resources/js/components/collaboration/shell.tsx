import { Form, Link } from '@inertiajs/react';
import { ArrowLeft, CheckCircle2, Settings } from 'lucide-react';
import type { ReactNode } from 'react';

import { Curriculum, type OutlineSection } from '@/components/learning/curriculum';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/form';
import { useT } from '@/i18n';
import AppLayout from '@/layouts/app-layout';
import { formatDate, formatDateTime } from '@/lib/utils';

export interface CourseRef {
    id: number;
    title: string;
    slug: string;
}

export interface ActivityRef {
    id: number;
    kind: string;
    title: string;
    intro: string | null;
    opens_at: string | null;
    closes_at: string | null;
    learner_url: string;
    teacher_url: string;
}

export interface Frame {
    sections: OutlineSection[];
    completed: boolean;
    completion_hint: string | null;
    manage: boolean;
}

/** The learner page frame every collaborative activity shares: header, intro, outline sidebar. */
export function ActivityShell({
    course,
    activity,
    frame,
    children,
    actions,
}: {
    course: CourseRef;
    activity: ActivityRef;
    frame?: Frame;
    children: ReactNode;
    actions?: ReactNode;
}) {
    const t = useT();
    return (
        <AppLayout title={`${activity.title} — ${course.title}`}>
            <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
                <Link
                    href={`/learn/${course.slug}`}
                    className="inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
                >
                    <ArrowLeft className="h-4 w-4" aria-hidden="true" /> {course.title}
                </Link>
                {frame?.manage ? (
                    <LinkButton href={activity.teacher_url} variant="outline" size="sm">
                        <Settings className="h-4 w-4" aria-hidden="true" /> {t('collaboration.set_up')}
                    </LinkButton>
                ) : null}
            </div>
            <div className="grid gap-6 lg:grid-cols-[1fr_300px]">
                <article className="min-w-0" aria-labelledby="activity-title">
                    <header className="mb-4 flex flex-col gap-2 sm:flex-row sm:items-start sm:justify-between">
                        <div>
                            <h1
                                id="activity-title"
                                className="font-serif text-[1.75rem] leading-[1.2] font-semibold sm:text-[2rem]"
                            >
                                {activity.title}
                            </h1>
                            {activity.closes_at ? (
                                <p className="mt-1 text-sm text-muted-foreground">
                                    {t('collaboration.closes', { date: formatDateTime(activity.closes_at) })}
                                </p>
                            ) : null}
                        </div>
                        <div className="flex flex-wrap items-center gap-2">
                            {actions}
                            {frame?.completed ? (
                                <span className="inline-flex shrink-0 items-center gap-1.5 rounded-md bg-success-soft px-2.5 py-1 text-sm font-medium text-success">
                                    <CheckCircle2 className="h-4 w-4" aria-hidden="true" />{' '}
                                    {t('collaboration.completed')}
                                </span>
                            ) : null}
                        </div>
                    </header>
                    {activity.intro ? (
                        <div
                            className="prose-lesson mb-6 max-w-none text-muted-foreground"
                            dangerouslySetInnerHTML={{ __html: activity.intro }}
                        />
                    ) : null}
                    {frame?.completion_hint && !frame.completed && !frame.manage ? (
                        <p className="mb-4 text-sm text-muted-foreground">
                            {t('collaboration.to_complete', { hint: frame.completion_hint })}
                        </p>
                    ) : null}
                    {children}
                </article>
                {frame ? (
                    <aside>
                        <Card>
                            <CardHeader>
                                <CardTitle className="text-base">{t('learning.contents')}</CardTitle>
                            </CardHeader>
                            <CardContent className="max-h-[70vh] overflow-y-auto">
                                <Curriculum sections={frame.sections} courseSlug={course.slug} mode="learner" compact />
                            </CardContent>
                        </Card>
                    </aside>
                ) : null}
            </div>
        </AppLayout>
    );
}

/** Reads the `XSRF-TOKEN` cookie for `fetch` calls outside Inertia. */
export function xsrfToken() {
    const match = document.cookie.split('; ').find((cookie) => cookie.startsWith('XSRF-TOKEN='));
    return match ? decodeURIComponent(match.slice('XSRF-TOKEN='.length)) : '';
}

/** Five buttons for a 1–5 rating, with the current choice marked for screen readers too. */
export function StarRating({
    value,
    onRate,
    label,
}: {
    value: number | null | undefined;
    onRate: (rating: number) => void;
    label: string;
}) {
    const t = useT();
    return (
        <div role="group" aria-label={label} className="flex gap-1">
            {[1, 2, 3, 4, 5].map((n) => (
                <button
                    key={n}
                    type="button"
                    onClick={() => onRate(n)}
                    aria-pressed={value === n}
                    aria-label={t('collaboration.rate_n', { n })}
                    className={`h-7 w-7 rounded border text-xs font-medium focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none ${
                        value !== null && value !== undefined && n <= value
                            ? 'border-gold bg-gold text-navy'
                            : 'bg-card text-muted-foreground hover:bg-muted'
                    }`}
                >
                    {n}
                </button>
            ))}
        </div>
    );
}

/** An accessible horizontal bar chart drawn in SVG, with a data table for screen readers. */
export function BarChart({ title, bars }: { title: string; bars: { label: string; count: number }[] }) {
    const t = useT();
    const max = Math.max(1, ...bars.map((bar) => bar.count));
    const total = bars.reduce((sum, bar) => sum + bar.count, 0);
    const rowHeight = 28;
    const labelWidth = 180;
    const width = 520;
    const height = bars.length * rowHeight + 8;
    return (
        <figure className="grid gap-2">
            <svg
                viewBox={`0 0 ${width} ${height}`}
                role="img"
                aria-labelledby={`${title}-chart`}
                className="w-full max-w-xl"
            >
                <title id={`${title}-chart`}>{title}</title>
                {bars.map((bar, index) => {
                    const y = index * rowHeight + 4;
                    const barWidth = ((width - labelWidth - 60) * bar.count) / max;
                    return (
                        <g key={bar.label}>
                            <text x={labelWidth - 8} y={y + 16} textAnchor="end" className="fill-current text-[12px]">
                                {bar.label.length > 28 ? `${bar.label.slice(0, 27)}…` : bar.label}
                            </text>
                            <rect
                                x={labelWidth}
                                y={y + 2}
                                width={Math.max(barWidth, bar.count > 0 ? 2 : 0)}
                                height={rowHeight - 10}
                                rx={3}
                                className="fill-navy dark:fill-gold"
                            />
                            <text x={labelWidth + barWidth + 6} y={y + 16} className="fill-current text-[12px]">
                                {bar.count}
                            </text>
                        </g>
                    );
                })}
            </svg>
            <figcaption className="sr-only">
                <table>
                    <caption>{title}</caption>
                    <thead>
                        <tr>
                            <th scope="col">{t('collaboration.option')}</th>
                            <th scope="col">{t('collaboration.count')}</th>
                        </tr>
                    </thead>
                    <tbody>
                        {bars.map((bar) => (
                            <tr key={bar.label}>
                                <th scope="row">{bar.label}</th>
                                <td>{bar.count}</td>
                            </tr>
                        ))}
                    </tbody>
                </table>
            </figcaption>
            <p className="text-xs text-muted-foreground">{t('collaboration.responses_total', { count: total })}</p>
        </figure>
    );
}

/** A collapsible comment thread with a one-line reply form. */
export function Comments({
    action,
    comments,
    label,
}: {
    action: string;
    comments: { id: number; author: string | null; body: string; created_at: string }[];
    label: string;
}) {
    const t = useT();
    return (
        <details className="rounded-md border p-3 text-sm">
            <summary className="cursor-pointer">{t('collaboration.comments', { count: comments.length })}</summary>
            <ul className="mt-2 grid gap-2">
                {comments.map((comment) => (
                    <li key={comment.id}>
                        <span className="font-medium">{comment.author}</span>{' '}
                        <span className="text-xs text-muted-foreground">{formatDate(comment.created_at)}</span>
                        <p className="whitespace-pre-line">{comment.body}</p>
                    </li>
                ))}
            </ul>
            <Form
                action={action}
                method="post"
                className="mt-2 flex gap-2"
                options={{ preserveScroll: true }}
                resetOnSuccess
            >
                {({ errors, processing }) => (
                    <>
                        <label className="flex-1">
                            <span className="sr-only">{t('collaboration.add_comment_on', { title: label })}</span>
                            <Input name="body" placeholder={t('collaboration.add_comment')} required />
                        </label>
                        <Button type="submit" size="sm" disabled={processing}>
                            {t('common.send')}
                        </Button>
                        {errors.body ? <span className="text-xs text-destructive">{errors.body}</span> : null}
                    </>
                )}
            </Form>
        </details>
    );
}
