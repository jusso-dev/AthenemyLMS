import { Head } from '@inertiajs/react';
import { BookOpen } from 'lucide-react';

import { PortalThemeScope } from '@/components/portal/portal-theme';
import type { PortalCourse, PortalOrganization, PortalTheme } from '@/components/portal/types';
import { formatMoney } from '@/lib/utils';

interface Props {
    organization: PortalOrganization;
    theme: PortalTheme;
    courses: PortalCourse[];
    layout: 'grid' | 'list';
    base_url: string;
}

export default function PortalEmbed({ organization, theme, courses, layout, base_url }: Props) {
    return (
        <PortalThemeScope theme={theme} className="min-h-screen p-3">
            <Head title={`Courses · ${organization.name}`} />
            {courses.length === 0 ? (
                <p className="p-4 text-sm text-muted-foreground">No courses are available yet.</p>
            ) : (
                <ul className={layout === 'list' ? 'grid gap-3' : 'grid gap-4 sm:grid-cols-2 lg:grid-cols-3'}>
                    {courses.map((course) => (
                        <li key={course.id}>
                            <a
                                href={`${base_url}/s/${organization.slug}/courses/${course.slug}`}
                                target="_blank"
                                rel="noopener"
                                className={`group flex overflow-hidden rounded-[var(--portal-radius)] border bg-card transition hover:shadow-md focus-visible:ring-2 focus-visible:ring-[var(--portal-accent)] focus-visible:outline-none ${layout === 'list' ? 'flex-row' : 'flex-col'}`}
                            >
                                <div
                                    className={`flex shrink-0 items-center justify-center bg-[var(--portal-primary)] ${layout === 'list' ? 'w-28' : 'aspect-video'}`}
                                >
                                    {course.thumbnail_url ? (
                                        <img src={course.thumbnail_url} alt="" className="h-full w-full object-cover" />
                                    ) : (
                                        <BookOpen className="h-8 w-8 text-[var(--portal-accent)]" aria-hidden="true" />
                                    )}
                                </div>
                                <div className="flex flex-1 flex-col gap-1 p-3">
                                    <span className="font-semibold group-hover:underline">{course.title}</span>
                                    {course.subtitle ? (
                                        <span className="line-clamp-2 text-xs text-muted-foreground">
                                            {course.subtitle}
                                        </span>
                                    ) : null}
                                    <span className="mt-auto text-xs font-medium text-[var(--portal-primary)] dark:text-[var(--portal-accent)]">
                                        {course.price_cents === 0
                                            ? 'Free'
                                            : formatMoney(course.price_cents, course.currency)}{' '}
                                        · {course.level}
                                    </span>
                                </div>
                            </a>
                        </li>
                    ))}
                </ul>
            )}
        </PortalThemeScope>
    );
}
