import { LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { PageHeader } from '@/components/ui/misc';
import { BadgeForm } from '@/components/badges/badge-form';
import { BadgeList } from '@/components/badges/badge-list';
import type { BadgeRow, CriteriaOptions } from '@/components/badges/types';
import AppLayout from '@/layouts/app-layout';

interface Props {
    organization: { id: number; name: string } | null;
    badges: BadgeRow[];
    options: CriteriaOptions;
    site: boolean;
}

export default function BadgesIndex({ organization, badges, options, site }: Props) {
    const action = site ? '/dashboard/badges?site=1' : `/dashboard/badges?organization=${organization?.id}`;

    return (
        <AppLayout title="Badges">
            <PageHeader
                eyebrow={site ? 'Site' : organization?.name}
                title="Badges"
                description="Open Badges that learners earn automatically or receive from a teacher, verifiable anywhere."
                actions={
                    site ? null : (
                        <LinkButton href="/dashboard/competencies" variant="outline">
                            Competency frameworks
                        </LinkButton>
                    )
                }
            />

            <Card className="mb-6">
                <CardHeader>
                    <CardTitle>{site ? 'Site badges' : 'Organisation badges'}</CardTitle>
                    <CardDescription>
                        {site
                            ? 'Site badges can be earned by anyone on the platform.'
                            : 'Course badges are managed from each course and listed here too.'}
                    </CardDescription>
                </CardHeader>
                <CardContent>
                    <BadgeList badges={badges} showCourse={!site} />
                </CardContent>
            </Card>

            <Card>
                <CardHeader>
                    <CardTitle>New badge</CardTitle>
                    <CardDescription>
                        Active badges are awarded straight away to anyone who already meets the criteria.
                    </CardDescription>
                </CardHeader>
                <CardContent>
                    <BadgeForm action={action} method="post" options={options} submitLabel="Create badge" />
                </CardContent>
            </Card>
        </AppLayout>
    );
}
