import { Link, usePage } from '@inertiajs/react';
import { ArrowRight, Award, BookOpen, GraduationCap, Users } from 'lucide-react';

import { LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { EmptyState, PageHeader, Progress, Stat } from '@/components/ui/misc';
import { Badge } from '@/components/ui/badge';
import { PlanStatusBadge } from '@/components/badges/badge-medal';
import type { AwardSummary, PlanSummary } from '@/components/badges/types';
import AppLayout from '@/layouts/app-layout';
import { formatDate, percent } from '@/lib/utils';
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

interface Props {
    learning: LearningCard[];
    teaching: { courses: number; published: number; learners: number } | null;
    badges: AwardSummary[];
    badge_count: number;
    plans: PlanSummary[];
}

function BadgesCard({ badges, count }: { badges: AwardSummary[]; count: number }) {
    return (
        <Card>
            <CardHeader className="flex-row items-center justify-between">
                <CardTitle>Badges earned</CardTitle>
                <LinkButton href="/dashboard/my-badges" variant="link" size="sm">
                    {count > 0 ? `All ${count}` : 'My badges'}
                </LinkButton>
            </CardHeader>
            <CardContent>
                {badges.length === 0 ? (
                    <p className="flex items-center gap-2 text-sm text-muted-foreground">
                        <Award className="h-4 w-4" aria-hidden="true" /> Complete courses to earn your first badge.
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
    return (
        <Card>
            <CardHeader className="flex-row items-center justify-between">
                <CardTitle>Learning plans</CardTitle>
                <LinkButton href="/dashboard/learning-plans" variant="link" size="sm">
                    All plans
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
                                    label={`${plan.name} progress`}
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

export default function Dashboard({ learning, teaching, badges, badge_count, plans }: Props) {
    const { auth } = usePage<SharedProps>().props;

    return (
        <AppLayout title="Dashboard">
            <PageHeader
                eyebrow={`Welcome back, ${auth.user?.name.split(' ')[0] ?? ''}`}
                title="Dashboard"
                description="Pick up where you left off and see what needs attention."
                actions={
                    teaching ? (
                        <LinkButton href="/dashboard/courses/create">
                            Create course <ArrowRight className="h-4 w-4" />
                        </LinkButton>
                    ) : (
                        <LinkButton href="/courses" variant="outline">
                            Browse catalogue
                        </LinkButton>
                    )
                }
            />

            {teaching ? (
                <div className="mb-8 grid gap-4 sm:grid-cols-3">
                    <Stat label="Courses" value={teaching.courses} />
                    <Stat label="Published" value={teaching.published} />
                    <Stat label="Learners" value={teaching.learners} />
                </div>
            ) : null}

            <Card>
                <CardHeader className="flex-row items-center justify-between">
                    <CardTitle>Continue learning</CardTitle>
                    <LinkButton href="/dashboard/my-courses" variant="link" size="sm">
                        All my courses
                    </LinkButton>
                </CardHeader>
                <CardContent>
                    {learning.length === 0 ? (
                        <EmptyState
                            icon={<GraduationCap className="h-8 w-8" />}
                            title="You're not enrolled in anything yet"
                            description="Find a course in the catalogue to start learning."
                            action={
                                <LinkButton href="/courses" size="sm">
                                    Browse courses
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
                                                <Badge variant="success">Completed</Badge>
                                            ) : null}
                                            {item.due_at && item.status !== 'completed' ? (
                                                <Badge variant="warning">Due {formatDate(item.due_at)}</Badge>
                                            ) : null}
                                        </div>
                                        <div className="mt-2 flex items-center gap-3">
                                            <Progress
                                                value={item.progress}
                                                label={`${item.title} progress`}
                                                className="max-w-xs"
                                            />
                                            <span className="text-xs text-muted-foreground tabular-nums">
                                                {item.progress}%
                                            </span>
                                        </div>
                                    </div>
                                    <LinkButton href={`/learn/${item.slug}`} size="sm" variant="outline">
                                        {item.progress > 0 ? 'Resume' : 'Start'}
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

            {!teaching ? (
                <p className="mt-6 flex items-center gap-2 text-sm text-muted-foreground">
                    <Users className="h-4 w-4" aria-hidden="true" /> Want to teach? Ask an organisation admin to make
                    you an instructor.
                </p>
            ) : null}
        </AppLayout>
    );
}
