import { Link } from '@inertiajs/react';
import { Target } from 'lucide-react';

import { PlanStatusBadge } from '@/components/badges/badge-medal';
import type { PlanSummary } from '@/components/badges/types';
import { Card, CardContent } from '@/components/ui/card';
import { EmptyState, PageHeader, Progress } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDate, percent } from '@/lib/utils';

export default function MyPlans({ plans }: { plans: PlanSummary[] }) {
    return (
        <AppLayout title="Learning plans">
            <PageHeader
                title="Learning plans"
                description="The competencies you're working towards, and the courses that build them."
            />

            {plans.length === 0 ? (
                <EmptyState
                    icon={<Target className="h-8 w-8" />}
                    title="No learning plans yet"
                    description="When your organisation assigns you a plan, it appears here."
                />
            ) : (
                <ul className="grid gap-4 md:grid-cols-2">
                    {plans.map((plan) => (
                        <li key={plan.id}>
                            <Card>
                                <CardContent className="grid gap-3 pt-6">
                                    <div className="flex items-start justify-between gap-2">
                                        <Link
                                            href={`/dashboard/learning-plans/${plan.id}`}
                                            className="font-semibold hover:underline"
                                        >
                                            {plan.name}
                                        </Link>
                                        <PlanStatusBadge status={plan.status} />
                                    </div>
                                    <div className="flex items-center gap-3">
                                        <Progress
                                            value={percent(plan.proficient, plan.total)}
                                            label={`${plan.name} progress`}
                                        />
                                        <span className="text-xs whitespace-nowrap text-muted-foreground tabular-nums">
                                            {plan.proficient} of {plan.total} competencies
                                        </span>
                                    </div>
                                    {plan.due_at ? (
                                        <p className="text-xs text-muted-foreground">Due {formatDate(plan.due_at)}</p>
                                    ) : null}
                                </CardContent>
                            </Card>
                        </li>
                    ))}
                </ul>
            )}
        </AppLayout>
    );
}
