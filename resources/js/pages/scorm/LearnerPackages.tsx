import { Link } from '@inertiajs/react';
import { PackageOpen } from 'lucide-react';

import { CourseLearnTabs, type CourseRef } from '@/components/social/course-tabs';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { EmptyState, PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

interface LearnerPackage {
    id: number;
    title: string;
    lesson_title: string | null;
    completion_status: string | null;
    score_raw: number | null;
    total_time_seconds: number | null;
}

export default function LearnerPackages({ course, packages }: { course: CourseRef; packages: LearnerPackage[] }) {
    return (
        <AppLayout title={`${course.title} · Interactive content`}>
            <PageHeader
                eyebrow={course.title}
                title="Interactive content"
                description="SCORM activities for this course."
            />
            <CourseLearnTabs course={course} />

            {packages.length === 0 ? (
                <EmptyState icon={<PackageOpen className="h-8 w-8" />} title="No interactive content yet" />
            ) : (
                <div className="grid gap-4 md:grid-cols-2">
                    {packages.map((item) => {
                        const done = item.completion_status === 'completed' || item.completion_status === 'passed';
                        return (
                            <Card key={item.id}>
                                <CardHeader>
                                    <CardTitle>
                                        <Link
                                            href={`/learn/${course.slug}/packages/${item.id}`}
                                            className="hover:underline"
                                        >
                                            {item.title}
                                        </Link>
                                    </CardTitle>
                                </CardHeader>
                                <CardContent className="flex flex-wrap items-center gap-2 text-sm text-muted-foreground">
                                    {item.lesson_title ? (
                                        <span>Lesson: {item.lesson_title}</span>
                                    ) : (
                                        <span>Optional activity</span>
                                    )}
                                    <Badge
                                        variant={done ? 'success' : item.completion_status ? 'warning' : 'secondary'}
                                        className="capitalize"
                                    >
                                        {item.completion_status ?? 'Not started'}
                                    </Badge>
                                    {item.score_raw !== null ? <span>Score {item.score_raw}</span> : null}
                                </CardContent>
                            </Card>
                        );
                    })}
                </div>
            )}
        </AppLayout>
    );
}
