import { Form, Link } from '@inertiajs/react';
import { ArrowLeft, Users } from 'lucide-react';

import { CourseManageTabs, type CourseRef } from '@/components/social/course-tabs';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface Attendee {
    user_id: number;
    name: string;
    email: string;
    joined_at: string | null;
    attended: boolean;
    marked: boolean;
}

interface Props {
    course: CourseRef;
    session: { id: number; title: string; starts_at: string; duration_minutes: number };
    attendees: Attendee[];
}

export default function Attendance({ course, session, attendees }: Props) {
    const base = `/dashboard/courses/${course.slug}/live-sessions`;
    const present = attendees.filter((attendee) => attendee.attended).length;

    return (
        <AppLayout title={`Attendance · ${session.title}`}>
            <Link
                href={base}
                className="mb-4 inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
            >
                <ArrowLeft className="h-4 w-4" /> Live sessions
            </Link>
            <PageHeader
                eyebrow={course.title}
                title={`Attendance: ${session.title}`}
                description={`${formatDateTime(session.starts_at)} · ${present} of ${attendees.length} attended. Opening the join link marks a learner present; adjust it here.`}
            />
            <CourseManageTabs course={course} />

            {attendees.length === 0 ? (
                <EmptyState icon={<Users className="h-8 w-8" />} title="No learners can attend this session yet" />
            ) : (
                <Table>
                    <thead>
                        <tr>
                            <Th>Learner</Th>
                            <Th>Joined</Th>
                            <Th>Status</Th>
                            <Th />
                        </tr>
                    </thead>
                    <tbody>
                        {attendees.map((attendee) => (
                            <tr key={attendee.user_id}>
                                <Td>
                                    <div className="font-medium">{attendee.name}</div>
                                    <div className="text-xs text-muted-foreground">{attendee.email}</div>
                                </Td>
                                <Td>{attendee.joined_at ? formatDateTime(attendee.joined_at) : '—'}</Td>
                                <Td>
                                    <Badge variant={attendee.attended ? 'success' : 'secondary'}>
                                        {attendee.attended ? 'Attended' : 'Absent'}
                                    </Badge>
                                    {attendee.marked ? (
                                        <span className="ml-2 text-xs text-muted-foreground">marked by staff</span>
                                    ) : null}
                                </Td>
                                <Td className="text-right">
                                    <Form
                                        action={`${base}/${session.id}/attendances`}
                                        method="post"
                                        options={{ preserveScroll: true }}
                                    >
                                        {({ processing }) => (
                                            <>
                                                <input type="hidden" name="user_id" value={attendee.user_id} />
                                                <input
                                                    type="hidden"
                                                    name="attended"
                                                    value={attendee.attended ? '0' : '1'}
                                                />
                                                <Button type="submit" size="sm" variant="outline" disabled={processing}>
                                                    {attendee.attended ? 'Mark absent' : 'Mark attended'}
                                                    <span className="sr-only"> {attendee.name}</span>
                                                </Button>
                                            </>
                                        )}
                                    </Form>
                                </Td>
                            </tr>
                        ))}
                    </tbody>
                </Table>
            )}
        </AppLayout>
    );
}
