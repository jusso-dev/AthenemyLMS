import { Link } from '@inertiajs/react';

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
    const price = course.price_cents === 0 ? 'Free' : formatMoney(course.price_cents, course.currency);

    return (
        <Link
            href={href ?? `/courses/${course.slug}`}
            className="group flex flex-col gap-4 rounded-md focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-4 focus-visible:ring-offset-background focus-visible:outline-none"
        >
            <div className="relative aspect-[16/10] overflow-hidden rounded-md border bg-paper-2">
                {course.thumbnail_url ? (
                    <img
                        src={course.thumbnail_url}
                        alt=""
                        className="h-full w-full object-cover transition-transform duration-300 ease-[cubic-bezier(0.16,1,0.3,1)] group-hover:scale-[1.02]"
                    />
                ) : (
                    <div className="flex h-full flex-col justify-between p-5">
                        <span className="h-px w-10 bg-gold" aria-hidden="true" />
                        <span
                            className="font-serif text-5xl leading-none font-semibold text-foreground/80"
                            aria-hidden="true"
                        >
                            {course.title.trim().charAt(0).toUpperCase()}
                        </span>
                    </div>
                )}
            </div>
            <div className="flex flex-1 flex-col gap-1.5">
                <h3 className="font-serif text-lg leading-snug font-semibold decoration-gold decoration-1 underline-offset-4 group-hover:underline">
                    {course.title}
                </h3>
                {course.subtitle ? (
                    <p className="line-clamp-2 text-sm text-muted-foreground">{course.subtitle}</p>
                ) : null}
                <p className="mt-auto flex flex-wrap items-center gap-x-2 pt-1 text-[0.8125rem] text-muted-foreground">
                    <span className="capitalize">{course.level}</span>
                    <span aria-hidden="true">·</span>
                    <span>{course.duration_minutes > 0 ? `${course.duration_minutes} min` : 'Self-paced'}</span>
                    <span aria-hidden="true">·</span>
                    <span className={course.price_cents === 0 ? 'text-success' : 'font-medium text-foreground'}>
                        {price}
                    </span>
                    {course.instructor?.name ? (
                        <span className="basis-full text-muted-foreground">{course.instructor.name}</span>
                    ) : null}
                </p>
            </div>
        </Link>
    );
}
