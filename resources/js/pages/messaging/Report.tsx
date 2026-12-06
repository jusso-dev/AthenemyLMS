import { Form } from '@inertiajs/react';

import { Badge } from '@/components/ui/badge';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface Props {
    report: {
        id: number;
        reason: string;
        status: 'open' | 'resolved';
        created_at: string;
        reporter: { name: string; email: string };
        reported_user: { name: string; email: string } | null;
    };
    messages: { id: number; body: string; created_at: string; user: { name: string; email: string } }[];
}

export default function MessageReport({ report, messages }: Props) {
    return (
        <AppLayout title="Reported conversation">
            <PageHeader
                eyebrow="Site admin"
                title="Reported conversation"
                description={`Reported by ${report.reporter.name} on ${formatDateTime(report.created_at)}.`}
                actions={
                    <>
                        <LinkButton href="/dashboard/admin/message-reports" variant="outline">
                            All reports
                        </LinkButton>
                        {report.status === 'open' ? (
                            <Form action={`/dashboard/admin/message-reports/${report.id}`} method="put">
                                <Button type="submit">Mark resolved</Button>
                            </Form>
                        ) : null}
                    </>
                }
            />
            <div className="grid gap-6 lg:grid-cols-[1fr_320px]">
                <Card>
                    <CardHeader>
                        <CardTitle>Messages</CardTitle>
                    </CardHeader>
                    <CardContent>
                        <ol className="flex flex-col gap-3">
                            {messages.map((message) => (
                                <li key={message.id} className="rounded-md border p-3 text-sm">
                                    <p className="text-xs text-muted-foreground">
                                        {message.user.name} · {formatDateTime(message.created_at)}
                                    </p>
                                    <p className="mt-1 whitespace-pre-wrap">{message.body}</p>
                                </li>
                            ))}
                        </ol>
                    </CardContent>
                </Card>
                <Card className="h-fit">
                    <CardHeader>
                        <CardTitle className="flex items-center gap-2">
                            Report{' '}
                            <Badge variant={report.status === 'open' ? 'warning' : 'success'}>{report.status}</Badge>
                        </CardTitle>
                    </CardHeader>
                    <CardContent className="grid gap-2 text-sm">
                        <p>
                            <span className="font-medium">About:</span>{' '}
                            {report.reported_user?.name ?? 'the conversation'}
                        </p>
                        <p className="whitespace-pre-wrap">{report.reason}</p>
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
