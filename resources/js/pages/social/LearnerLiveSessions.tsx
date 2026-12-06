import { CalendarPlus, ExternalLink, PlayCircle, Video } from 'lucide-react';

import { CourseLearnTabs, type CourseRef } from '@/components/social/course-tabs';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { EmptyState, PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface Session {
    id: number;
    title: string;
    provider_url: string;
    recording_url: string | null;
    starts_at: string;
    duration_minutes: number;
    status: string;
    cohort_name: string | null;
}

export default function LearnerLiveSessions({
    course,
    sessions,
    now,
}: {
    course: CourseRef;
    sessions: Session[];
    now: string;
}) {
    const current = new Date(now).getTime();
    const upcoming = sessions.filter(
        (session) => new Date(session.starts_at).getTime() + session.duration_minutes * 60_000 >= current,
    );
    const past = sessions.filter((session) => !upcoming.includes(session)).reverse();

    return (
        <AppLayout title={`${course.title} · Live sessions`}>
            <PageHeader
                eyebrow={course.title}
                title="Live sessions"
                description="Join live classes or catch up on recordings."
            />
            <CourseLearnTabs course={course} />

            {sessions.length === 0 ? (
                <EmptyState icon={<Video className="h-8 w-8" />} title="No live sessions scheduled" />
            ) : (
                <div className="grid gap-8">
                    <SessionList title="Upcoming" sessions={upcoming} course={course} />
                    <SessionList title="Past sessions" sessions={past} course={course} />
                </div>
            )}
        </AppLayout>
    );
}

function SessionList({ title, sessions, course }: { title: string; sessions: Session[]; course: CourseRef }) {
    if (sessions.length === 0) return null;

    return (
        <section aria-labelledby={`${title}-heading`}>
            <h2 id={`${title}-heading`} className="mb-3 font-serif text-lg font-semibold">
                {title}
            </h2>
            <div className="grid gap-4 md:grid-cols-2">
                {sessions.map((session) => (
                    <Card key={session.id}>
                        <CardHeader>
                            <CardTitle className="flex items-center gap-2">
                                {session.title}
                                {session.status !== 'scheduled' ? (
                                    <Badge variant="secondary" className="capitalize">
                                        {session.status}
                                    </Badge>
                                ) : null}
                            </CardTitle>
                            <CardDescription>
                                {formatDateTime(session.starts_at)} · {session.duration_minutes} min
                                {session.cohort_name ? ` · ${session.cohort_name}` : ''}
                            </CardDescription>
                        </CardHeader>
                        <CardContent className="flex flex-wrap gap-3 text-sm">
                            {session.status === 'scheduled' ? (
                                <a
                                    href={`/learn/${course.slug}/live-sessions/${session.id}/join`}
                                    target="_blank"
                                    rel="noopener noreferrer"
                                    className="inline-flex items-center gap-1 text-primary hover:underline"
                                >
                                    <ExternalLink className="h-4 w-4" aria-hidden="true" /> Join
                                    <span className="sr-only"> {session.title}</span>
                                </a>
                            ) : null}
                            {session.recording_url ? (
                                <a
                                    href={session.recording_url}
                                    target="_blank"
                                    rel="noopener noreferrer"
                                    className="inline-flex items-center gap-1 text-primary hover:underline"
                                >
                                    <PlayCircle className="h-4 w-4" aria-hidden="true" /> Recording
                                </a>
                            ) : null}
                            <a
                                href={`/learn/${course.slug}/live-sessions/${session.id}/ics`}
                                className="inline-flex items-center gap-1 text-primary hover:underline"
                            >
                                <CalendarPlus className="h-4 w-4" aria-hidden="true" /> Add to calendar
                            </a>
                        </CardContent>
                    </Card>
                ))}
            </div>
        </section>
    );
}
