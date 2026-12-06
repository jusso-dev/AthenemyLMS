import { CourseNav } from '@/components/authoring/course-nav';
import type { CourseStatus } from '@/components/authoring/types';
import { BadgeForm } from '@/components/badges/badge-form';
import { BadgeList } from '@/components/badges/badge-list';
import type { BadgeRow, CriteriaOptions } from '@/components/badges/types';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import AppLayout from '@/layouts/app-layout';

interface Props {
    course: { id: number; slug: string; title: string; status: CourseStatus };
    badges: BadgeRow[];
    options: CriteriaOptions;
}

export default function CourseBadges({ course, badges, options }: Props) {
    return (
        <AppLayout title={`${course.title} · Badges`}>
            <CourseNav course={course} />

            <Card className="mb-6">
                <CardHeader>
                    <CardTitle>Course badges</CardTitle>
                    <CardDescription>
                        Recognise learners who complete this course or pass its assessments.
                    </CardDescription>
                </CardHeader>
                <CardContent>
                    <BadgeList badges={badges} />
                </CardContent>
            </Card>

            <Card>
                <CardHeader>
                    <CardTitle>New course badge</CardTitle>
                </CardHeader>
                <CardContent>
                    <BadgeForm
                        action={`/dashboard/courses/${course.slug}/badges`}
                        method="post"
                        options={options}
                        submitLabel="Create badge"
                        defaultCriterion={{ type: 'course_completion', course_id: course.id }}
                    />
                </CardContent>
            </Card>
        </AppLayout>
    );
}
