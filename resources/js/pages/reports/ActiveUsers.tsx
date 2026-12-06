import { Link } from '@inertiajs/react';

import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { EmptyState, PageHeader, Stat } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { cn, formatDate } from '@/lib/utils';

interface Props {
    series: { day: string; users: number }[];
    days: number;
}

export default function ActiveUsers({ series, days }: Props) {
    const peak = Math.max(1, ...series.map((point) => point.users));
    const average = series.length ? Math.round(series.reduce((sum, point) => sum + point.users, 0) / series.length) : 0;

    return (
        <AppLayout title="Active users">
            <PageHeader
                eyebrow="Site reports"
                title="Active users"
                description="Distinct people who did something (a request or a learning event) each day."
                actions={
                    <nav aria-label="Range" className="flex gap-1 rounded-md border bg-muted/40 p-1">
                        {[7, 30, 90].map((range) => (
                            <Link
                                key={range}
                                href={`/dashboard/admin/reports/active-users?days=${range}`}
                                aria-current={range === days ? 'page' : undefined}
                                className={cn(
                                    'rounded px-3 py-1 text-xs font-medium',
                                    range === days && 'bg-card shadow-sm',
                                )}
                            >
                                {range} days
                            </Link>
                        ))}
                    </nav>
                }
            />
            <div className="mb-6 grid gap-4 sm:grid-cols-3">
                <Stat label="Peak day" value={peak === 1 && series.length === 0 ? 0 : peak} />
                <Stat label="Daily average" value={average} />
                <Stat label="Days with activity" value={series.length} />
            </div>
            <Card>
                <CardHeader>
                    <CardTitle className="text-base">Daily active users, last {days} days</CardTitle>
                </CardHeader>
                <CardContent>
                    {series.length === 0 ? (
                        <EmptyState title="No activity yet" />
                    ) : (
                        <>
                            <div className="flex h-48 items-end gap-1" aria-hidden="true">
                                {series.map((point) => (
                                    <div
                                        key={point.day}
                                        title={`${formatDate(point.day)}: ${point.users}`}
                                        className="flex-1 rounded-t bg-navy"
                                        style={{ height: `${Math.max(4, (point.users / peak) * 100)}%` }}
                                    />
                                ))}
                            </div>
                            <table className="sr-only">
                                <caption>Daily active users</caption>
                                <thead>
                                    <tr>
                                        <th scope="col">Day</th>
                                        <th scope="col">Users</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {series.map((point) => (
                                        <tr key={point.day}>
                                            <td>{point.day}</td>
                                            <td>{point.users}</td>
                                        </tr>
                                    ))}
                                </tbody>
                            </table>
                            <div className="mt-2 flex justify-between text-xs text-muted-foreground">
                                <span>{formatDate(series[0].day)}</span>
                                <span>{formatDate(series[series.length - 1].day)}</span>
                            </div>
                        </>
                    )}
                </CardContent>
            </Card>
        </AppLayout>
    );
}
