import { Link } from '@inertiajs/react';
import { ClipboardCheck } from 'lucide-react';

import { Card, CardContent } from '@/components/ui/card';
import { EmptyState, PageHeader, Progress } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

interface CourseGrade {
    id: number;
    title: string;
    slug: string;
    completion: number;
    overall: number | null;
    graded: number;
    total: number;
}

export default function Grades({ courses }: { courses: CourseGrade[] }) {
    return (
        <AppLayout title="Grades">
            <PageHeader title="Grades" description="Your results across every course you're enrolled in." />

            {courses.length === 0 ? (
                <EmptyState
                    icon={<ClipboardCheck className="h-8 w-8" />}
                    title="No grades yet"
                    description="Enrol in a course and complete an assessment to see your grades here."
                />
            ) : (
                <div className="grid gap-4 md:grid-cols-2">
                    {courses.map((course) => (
                        <Link
                            key={course.id}
                            href={`/dashboard/grades/${course.slug}`}
                            className="rounded-lg focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
                        >
                            <Card className="h-full transition-colors hover:border-gold">
                                <CardContent className="grid gap-3 pt-6">
                                    <div className="flex items-start justify-between gap-3">
                                        <h2 className="font-semibold">{course.title}</h2>
                                        <div className="text-right">
                                            <div className="text-2xl font-semibold tabular-nums">
                                                {course.overall === null ? '—' : `${course.overall}%`}
                                            </div>
                                            <div className="text-xs text-muted-foreground">course grade</div>
                                        </div>
                                    </div>
                                    <div className="text-sm text-muted-foreground">
                                        {course.graded} of {course.total} graded items
                                    </div>
                                    <div className="grid gap-1">
                                        <Progress
                                            value={course.completion}
                                            label={`${course.title} lesson completion`}
                                        />
                                        <span className="text-xs text-muted-foreground">
                                            {course.completion}% of lessons complete
                                        </span>
                                    </div>
                                </CardContent>
                            </Card>
                        </Link>
                    ))}
                </div>
            )}
        </AppLayout>
    );
}
