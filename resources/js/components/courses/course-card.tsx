import { Link } from '@inertiajs/react';
import { BookOpen } from 'lucide-react';

import { Badge } from '@/components/ui/badge';
import { formatMoney } from '@/lib/utils';

export interface CourseCardData {
    id: number;
    title: string;
    slug: string;
    subtitle: string | null;
    thumbnail_url: string | null;
    price_cents: number;
    currency: string;
    level: string;
    duration_minutes: number;
    instructor?: { name: string } | null;
}

export function CourseCard({ course, href }: { course: CourseCardData; href?: string }) {
    return (
        <Link
            href={href ?? `/courses/${course.slug}`}
            className="group flex flex-col overflow-hidden rounded-lg border bg-card transition-shadow hover:shadow-md focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
        >
            <div className="flex aspect-video items-center justify-center bg-navy">
                {course.thumbnail_url ? (
                    <img src={course.thumbnail_url} alt="" className="h-full w-full object-cover" />
                ) : (
                    <BookOpen className="h-10 w-10 text-gold" aria-hidden="true" />
                )}
            </div>
            <div className="flex flex-1 flex-col gap-2 p-4">
                <div className="flex items-center gap-2">
                    <Badge variant="secondary">{course.level}</Badge>
                    <Badge variant={course.price_cents === 0 ? 'success' : 'gold'}>
                        {course.price_cents === 0 ? 'Free' : formatMoney(course.price_cents, course.currency)}
                    </Badge>
                </div>
                <h3 className="font-semibold group-hover:text-primary">{course.title}</h3>
                {course.subtitle ? (
                    <p className="line-clamp-2 text-sm text-muted-foreground">{course.subtitle}</p>
                ) : null}
                <div className="mt-auto pt-2 text-xs text-muted-foreground">
                    {course.instructor?.name ? `${course.instructor.name} · ` : ''}
                    {course.duration_minutes > 0 ? `${course.duration_minutes} min` : 'Self-paced'}
                </div>
            </div>
        </Link>
    );
}
