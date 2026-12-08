import { Form } from '@inertiajs/react';
import { ExternalLink } from 'lucide-react';

import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { EmptyState, PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

interface Props {
    course: { id: number; title: string; slug: string };
    links: { id: number; title: string; description: string | null; tool: string }[];
}

export default function LearnerLinks({ course, links }: Props) {
    return (
        <AppLayout title={`External activities — ${course.title}`}>
            <PageHeader
                eyebrow={course.title}
                title="External activities"
                actions={
                    <LinkButton href={`/learn/${course.slug}`} variant="outline">
                        Back to course
                    </LinkButton>
                }
            />
            {links.length === 0 ? (
                <EmptyState title="No external activities" description="This course doesn't use external tools." />
            ) : (
                <div className="grid gap-4 sm:grid-cols-2">
                    {links.map((link) => (
                        <Card key={link.id}>
                            <CardHeader>
                                <CardTitle className="text-base">{link.title}</CardTitle>
                                <CardDescription>{link.tool}</CardDescription>
                            </CardHeader>
                            <CardContent className="grid gap-3">
                                {link.description ? (
                                    <p className="text-sm text-muted-foreground">{link.description}</p>
                                ) : null}
                                <Form action={`/learn/${course.slug}/tools/${link.id}/launch`} method="post">
                                    <Button type="submit" size="sm">
                                        <ExternalLink className="h-4 w-4" aria-hidden="true" /> Launch
                                        <span className="sr-only"> {link.title}</span>
                                    </Button>
                                </Form>
                            </CardContent>
                        </Card>
                    ))}
                </div>
            )}
        </AppLayout>
    );
}
