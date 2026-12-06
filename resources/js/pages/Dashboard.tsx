import { Link, usePage } from '@inertiajs/react';
import { ArrowRight, Award, BookOpen, CalendarClock, ClipboardCheck, GraduationCap, Users, Video } from 'lucide-react';

import { LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { EmptyState, PageHeader, Progress, Stat } from '@/components/ui/misc';
import { Badge } from '@/components/ui/badge';
import { PlanStatusBadge } from '@/components/badges/badge-medal';
import type { AwardSummary, PlanSummary } from '@/components/badges/types';
import { useT } from '@/i18n';
import AppLayout from '@/layouts/app-layout';
import { cn, formatDate, formatDateTime, percent } from '@/lib/utils';
import type { SharedProps } from '@/types';

interface LearningCard {
    course_id: number;
    title: string;
    slug: string;
    thumbnail_url: string | null;
    status: 'active' | 'completed';
    progress: number;
    due_at: string | null;
}

type TimelineWindow = 'next7' | 'next30' | 'overdue';

interface TimelineItem {
    kind: 'assessment' | 'course_due' | 'live_session';
    title: string;
    course_title: string;
    course_slug: string;
    due_at: string;
    url: string;
}

interface Props {
    learning: LearningCard[];
    teaching: { courses: number; published: number; learners: number } | null;
    badges: AwardSummary[];
    badge_count: number;
    plans: PlanSummary[];
    timeline: TimelineItem[];
    timeline_window: TimelineWindow;
}

function BadgesCard({ badges, count }: { badges: AwardSummary[]; count: number }) {
    const t = useT();
    return (
        <Card>
            <CardHeader className="flex-row items-center justify-between">
                <CardTitle>{t('dashboard.badges.title')}</CardTitle>
                <LinkButton href="/dashboard/my-badges" variant="link" size="sm">
                    {count > 0 ? t('dashboard.badges.all', { count }) : t('dashboard.badges.mine')}
                </LinkButton>
            </CardHeader>
            <CardContent>
                {badges.length === 0 ? (
                    <p className="flex items-center gap-2 text-sm text-muted-foreground">
                        <Award className="h-4 w-4" aria-hidden="true" /> {t('dashboard.badges.empty')}
                    </p>
                ) : (
                    <ul className="flex flex-wrap gap-4">
                        {badges.map((award) => (
                            <li key={award.uuid}>
                                <Link
                                    href={`/dashboard/my-badges/${award.uuid}`}
                                    className="flex w-24 flex-col items-center gap-1 text-center text-xs hover:underline"
                                >
                                    <img
                                        src={award.image_url}
                                        alt=""
                                        className="h-16 w-16 rounded-full object-contain"
                                    />
                                    <span className="line-clamp-2">{award.badge_name}</span>
                                </Link>
                            </li>
                        ))}
                    </ul>
                )}
            </CardContent>
        </Card>
    );
}

function PlansCard({ plans }: { plans: PlanSummary[] }) {
    const t = useT();
    return (
        <Card>
            <CardHeader className="flex-row items-center justify-between">
                <CardTitle>{t('dashboard.plans.title')}</CardTitle>
                <LinkButton href="/dashboard/learning-plans" variant="link" size="sm">
                    {t('dashboard.plans.all')}
                </LinkButton>
            </CardHeader>
            <CardContent>
                <ul className="grid gap-3">
                    {plans.slice(0, 3).map((plan) => (
                        <li key={plan.id} className="grid gap-1">
                            <div className="flex items-center justify-between gap-2 text-sm">
                                <Link
                                    href={`/dashboard/learning-plans/${plan.id}`}
                                    className="truncate font-medium hover:underline"
                                >
                                    {plan.name}
                                </Link>
                                <PlanStatusBadge status={plan.status} />
                            </div>
                            <div className="flex items-center gap-2">
                                <Progress
                                    value={percent(plan.proficient, plan.total)}
                                    label={t('dashboard.plans.progress', { name: plan.name })}
                                />
                                <span className="text-xs whitespace-nowrap text-muted-foreground tabular-nums">
                                    {plan.proficient}/{plan.total}
                                </span>
                            </div>
                        </li>
                    ))}
                </ul>
            </CardContent>
        </Card>
    );
}

export default function Dashboard({
    learning,
    teaching,
    badges,
    badge_count,
    plans,
    timeline,
    timeline_window,
}: Props) {
    const { auth } = usePage<SharedProps>().props;
    const t = useT();

    return (
        <AppLayout title={t('dashboard.title')}>
            <PageHeader
                eyebrow={t('dashboard.welcome', { name: auth.user?.name.split(' ')[0] ?? '' })}
                title={t('dashboard.title')}
                description={t('dashboard.description')}
                actions={
                    teaching ? (
                        <LinkButton href="/dashboard/courses/create">
                            {t('dashboard.create_course')} <ArrowRight className="h-4 w-4" aria-hidden="true" />
                        </LinkButton>
                    ) : (
                        <LinkButton href="/courses" variant="outline">
                            {t('dashboard.browse_catalogue')}
                        </LinkButton>
                    )
                }
            />

            {teaching ? (
                <div className="mb-8 grid gap-4 sm:grid-cols-3">
                    <Stat label={t('dashboard.stats.courses')} value={teaching.courses} />
                    <Stat label={t('dashboard.stats.published')} value={teaching.published} />
                    <Stat label={t('dashboard.stats.learners')} value={teaching.learners} />
                </div>
            ) : null}

            <Timeline items={timeline} window={timeline_window} />

            <Card>
                <CardHeader className="flex-row items-center justify-between">
                    <CardTitle>{t('dashboard.continue_learning')}</CardTitle>
                    <LinkButton href="/dashboard/my-courses" variant="link" size="sm">
                        {t('dashboard.all_my_courses')}
                    </LinkButton>
                </CardHeader>
                <CardContent>
                    {learning.length === 0 ? (
                        <EmptyState
                            icon={<GraduationCap className="h-8 w-8" />}
                            title={t('dashboard.empty_title')}
                            description={t('dashboard.empty_description')}
                            action={
                                <LinkButton href="/courses" size="sm">
                                    {t('dashboard.browse_courses')}
                                </LinkButton>
                            }
                        />
                    ) : (
                        <ul className="divide-y">
                            {learning.map((item) => (
                                <li
                                    key={item.course_id}
                                    className="flex flex-col gap-3 py-4 sm:flex-row sm:items-center"
                                >
                                    <div className="flex h-12 w-12 shrink-0 items-center justify-center rounded-md bg-navy">
                                        <BookOpen className="h-5 w-5 text-gold" aria-hidden="true" />
                                    </div>
                                    <div className="min-w-0 flex-1">
                                        <div className="flex items-center gap-2">
                                            <span className="truncate font-medium">{item.title}</span>
                                            {item.status === 'completed' ? (
                                                <Badge variant="success">{t('learning.completed')}</Badge>
                                            ) : null}
                                            {item.due_at && item.status !== 'completed' ? (
                                                <Badge variant="warning">
                                                    {t('learning.due', { date: formatDate(item.due_at) })}
                                                </Badge>
                                            ) : null}
                                        </div>
                                        <div className="mt-2 flex items-center gap-3">
                                            <Progress
                                                value={item.progress}
                                                label={t('dashboard.progress_of', { title: item.title })}
                                                className="max-w-xs"
                                            />
                                            <span className="text-xs text-muted-foreground tabular-nums">
                                                {item.progress}%
                                            </span>
                                        </div>
                                    </div>
                                    <LinkButton href={`/learn/${item.slug}`} size="sm" variant="outline">
                                        {item.progress > 0 ? t('dashboard.resume') : t('dashboard.start')}
                                    </LinkButton>
                                </li>
                            ))}
                        </ul>
                    )}
                </CardContent>
            </Card>

            <div className={`mt-6 grid gap-6 ${plans.length > 0 ? 'lg:grid-cols-2' : ''}`}>
                <BadgesCard badges={badges} count={badge_count} />
                {plans.length > 0 ? <PlansCard plans={plans} /> : null}
            </div>

            <div className={cn('mt-6 grid gap-6', plans.length > 0 && 'lg:grid-cols-2')}>
                <BadgesCard badges={badges} count={badge_count} />
                {plans.length > 0 ? <PlansCard plans={plans} /> : null}
            </div>

            {!teaching ? (
                <p className="mt-6 flex items-center gap-2 text-sm text-muted-foreground">
                    <Users className="h-4 w-4" aria-hidden="true" /> {t('dashboard.want_to_teach')}
                </p>
            ) : null}
        </AppLayout>
    );
}

const windows: TimelineWindow[] = ['next7', 'next30', 'overdue'];
const kindIcons = { assessment: ClipboardCheck, course_due: CalendarClock, live_session: Video } as const;

function Timeline({ items, window }: { items: TimelineItem[]; window: TimelineWindow }) {
    const t = useT();

    return (
        <Card className="mb-6">
            <CardHeader className="flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
                <CardTitle id="timeline-heading">{t('dashboard.timeline.title')}</CardTitle>
                <nav
                    aria-label={t('dashboard.timeline.filter')}
                    className="flex gap-1 rounded-md border bg-muted/40 p-1"
                >
                    {windows.map((option) => (
                        <Link
                            key={option}
                            href={`/dashboard?timeline=${option}`}
                            only={['timeline', 'timeline_window']}
                            preserveScroll
                            aria-current={option === window ? 'page' : undefined}
                            className={cn(
                                'rounded px-3 py-1 text-xs font-medium text-muted-foreground hover:text-foreground',
                                option === window && 'bg-card text-foreground shadow-sm',
                            )}
                        >
                            {t(`dashboard.timeline.windows.${option}`)}
                        </Link>
                    ))}
                </nav>
            </CardHeader>
            <CardContent>
                {items.length === 0 ? (
                    <p className="text-sm text-muted-foreground">{t(`dashboard.timeline.empty.${window}`)}</p>
                ) : (
                    <ol aria-labelledby="timeline-heading" className="flex flex-col divide-y">
                        {items.map((item) => {
                            const Icon = kindIcons[item.kind];
                            return (
                                <li
                                    key={`${item.kind}-${item.url}-${item.due_at}`}
                                    className="flex items-center gap-3 py-3"
                                >
                                    <Icon
                                        className={cn(
                                            'h-4 w-4 shrink-0',
                                            window === 'overdue' ? 'text-destructive' : 'text-gold',
                                        )}
                                        aria-hidden="true"
                                    />
                                    <div className="min-w-0 flex-1">
                                        <Link href={item.url} className="font-medium hover:underline">
                                            {item.title}
                                        </Link>
                                        <p className="text-xs text-muted-foreground">
                                            {t(`dashboard.timeline.kinds.${item.kind}`)} · {item.course_title}
                                        </p>
                                    </div>
                                    <time
                                        dateTime={item.due_at}
                                        className="shrink-0 text-xs text-muted-foreground tabular-nums"
                                    >
                                        {window === 'overdue'
                                            ? t('dashboard.timeline.was_due', { date: formatDateTime(item.due_at) })
                                            : formatDateTime(item.due_at)}
                                    </time>
                                </li>
                            );
                        })}
                    </ol>
                )}
            </CardContent>
        </Card>
    );
}
