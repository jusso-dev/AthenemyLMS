import { Link } from '@inertiajs/react';
import { BookOpen, Clock, Layers } from 'lucide-react';

import { PortalFrame } from '@/components/portal/portal-frame';
import { portalButton } from '@/components/portal/portal-theme';
import type { PortalOrganization, PortalTheme } from '@/components/portal/types';
import { formatMoney } from '@/lib/utils';

interface Props {
    organization: PortalOrganization;
    theme: PortalTheme;
    course: {
        id: number;
        title: string;
        slug: string;
        subtitle: string | null;
        description: string | null;
        thumbnail_url: string | null;
        price_cents: number;
        currency: string;
        level: string;
        duration_minutes: number;
        instructor: { name: string; bio: string | null } | null;
        sections_count?: number;
    };
    signed_in: boolean;
}

export default function PortalCourse({ organization, theme, course, signed_in }: Props) {
    return (
        <PortalFrame
            organization={organization}
            theme={theme}
            title={course.title}
            description={course.subtitle}
            signedIn={signed_in}
        >
            <section className="bg-[var(--portal-primary)] text-white">
                <div className="mx-auto grid max-w-6xl gap-10 px-4 py-16 sm:px-6 md:grid-cols-[1fr_22rem]">
                    <div>
                        <Link
                            href={`/s/${organization.slug}/courses`}
                            className="text-sm text-white/70 hover:text-white"
                        >
                            ← All courses
                        </Link>
                        <h1 className="mt-4 text-3xl font-semibold tracking-tight sm:text-4xl">{course.title}</h1>
                        {course.subtitle ? <p className="mt-3 text-lg text-white/80">{course.subtitle}</p> : null}
                        <dl className="mt-6 flex flex-wrap gap-5 text-sm text-white/80">
                            <div className="flex items-center gap-2">
                                <Layers className="h-4 w-4" aria-hidden="true" />
                                <dt className="sr-only">Level</dt>
                                <dd>{course.level}</dd>
                            </div>
                            <div className="flex items-center gap-2">
                                <Clock className="h-4 w-4" aria-hidden="true" />
                                <dt className="sr-only">Duration</dt>
                                <dd>
                                    {course.duration_minutes > 0 ? `${course.duration_minutes} minutes` : 'Self-paced'}
                                </dd>
                            </div>
                            {course.sections_count !== undefined ? (
                                <div className="flex items-center gap-2">
                                    <BookOpen className="h-4 w-4" aria-hidden="true" />
                                    <dt className="sr-only">Sections</dt>
                                    <dd>{course.sections_count} sections</dd>
                                </div>
                            ) : null}
                        </dl>
                    </div>
                    <div className="rounded-xl bg-card p-6 text-foreground shadow-lg">
                        {course.thumbnail_url ? (
                            <img
                                src={course.thumbnail_url}
                                alt=""
                                className="mb-4 aspect-video w-full rounded-lg object-cover"
                            />
                        ) : null}
                        <div className="text-2xl font-semibold">
                            {course.price_cents === 0 ? 'Free' : formatMoney(course.price_cents, course.currency)}
                        </div>
                        <Link href={`/courses/${course.slug}`} className={`${portalButton('primary')} mt-4 w-full`}>
                            {signed_in ? 'View and enrol' : 'Sign in to enrol'}
                        </Link>
                        {course.instructor ? (
                            <p className="mt-4 text-sm text-muted-foreground">Taught by {course.instructor.name}</p>
                        ) : null}
                    </div>
                </div>
            </section>
            {course.description ? (
                <section className="mx-auto max-w-3xl px-4 py-12 sm:px-6">
                    <h2 className="text-xl font-semibold">About this course</h2>
                    <div className="mt-3 leading-relaxed whitespace-pre-line text-muted-foreground">
                        {course.description}
                    </div>
                </section>
            ) : null}
        </PortalFrame>
    );
}
