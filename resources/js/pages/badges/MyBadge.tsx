import { AwardStateBadge, BadgeMedal } from '@/components/badges/badge-medal';
import { SharePanel } from '@/components/badges/share-panel';
import type { AwardSummary } from '@/components/badges/types';
import { LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDate } from '@/lib/utils';

export default function MyBadge({ award, criteria }: { award: AwardSummary; criteria: string }) {
    return (
        <AppLayout title={award.badge_name}>
            <PageHeader
                eyebrow="My badges"
                title={award.badge_name}
                actions={
                    <LinkButton href="/dashboard/my-badges" variant="outline">
                        All badges
                    </LinkButton>
                }
            />

            <div className="grid gap-6 lg:grid-cols-[1fr_2fr]">
                <Card>
                    <CardContent className="flex flex-col items-center gap-3 pt-6 text-center">
                        <BadgeMedal src={award.image_url} name={award.badge_name} className="h-40 w-40" />
                        <AwardStateBadge state={award.state} />
                        <dl className="grid w-full grid-cols-2 gap-2 text-left text-sm">
                            <dt className="text-muted-foreground">Issued by</dt>
                            <dd>{award.issuer}</dd>
                            {award.course ? (
                                <>
                                    <dt className="text-muted-foreground">Course</dt>
                                    <dd>{award.course}</dd>
                                </>
                            ) : null}
                            <dt className="text-muted-foreground">Earned</dt>
                            <dd>{formatDate(award.issued_at)}</dd>
                            <dt className="text-muted-foreground">Expires</dt>
                            <dd>{award.expires_at ? formatDate(award.expires_at) : 'Never'}</dd>
                        </dl>
                    </CardContent>
                </Card>

                <div className="grid content-start gap-6">
                    <Card>
                        <CardHeader>
                            <CardTitle>About this badge</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-3 text-sm">
                            <p>{award.badge_description}</p>
                            <p className="text-muted-foreground">{criteria}</p>
                        </CardContent>
                    </Card>
                    <Card>
                        <CardHeader>
                            <CardTitle>Share</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <SharePanel award={award} />
                        </CardContent>
                    </Card>
                </div>
            </div>
        </AppLayout>
    );
}
