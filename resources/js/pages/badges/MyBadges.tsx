import { Link } from '@inertiajs/react';
import { Award } from 'lucide-react';

import { AwardStateBadge, BadgeMedal } from '@/components/badges/badge-medal';
import type { AwardSummary } from '@/components/badges/types';
import { LinkButton } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { EmptyState, PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDate } from '@/lib/utils';

export default function MyBadges({ awards }: { awards: AwardSummary[] }) {
    return (
        <AppLayout title="My badges">
            <PageHeader
                title="My badges"
                description="Badges you've earned. Each one has a public link anyone can use to verify it."
            />

            {awards.length === 0 ? (
                <EmptyState
                    icon={<Award className="h-8 w-8" />}
                    title="No badges yet"
                    description="Complete courses and pass assessments to start earning badges."
                    action={
                        <LinkButton href="/dashboard/my-courses" size="sm">
                            Go to my courses
                        </LinkButton>
                    }
                />
            ) : (
                <ul className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
                    {awards.map((award) => (
                        <li key={award.uuid}>
                            <Card className="h-full">
                                <CardContent className="flex h-full flex-col items-center gap-3 pt-6 text-center">
                                    <BadgeMedal src={award.image_url} name={award.badge_name} />
                                    <Link
                                        href={`/dashboard/my-badges/${award.uuid}`}
                                        className="font-semibold hover:underline"
                                    >
                                        {award.badge_name}
                                    </Link>
                                    <p className="text-xs text-muted-foreground">
                                        {award.issuer}
                                        {award.course ? ` · ${award.course}` : ''}
                                    </p>
                                    <div className="mt-auto flex items-center gap-2 text-xs text-muted-foreground">
                                        <AwardStateBadge state={award.state} />
                                        Earned {formatDate(award.issued_at)}
                                    </div>
                                </CardContent>
                            </Card>
                        </li>
                    ))}
                </ul>
            )}
        </AppLayout>
    );
}
