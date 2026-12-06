import { Form } from '@inertiajs/react';
import { Award, BookOpen, Clock, KeyRound, LibraryBig, ListChecks, ShoppingCart } from 'lucide-react';

import { Curriculum, type OutlineSection } from '@/components/learning/curriculum';
import { Badge } from '@/components/ui/badge';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input } from '@/components/ui/form';
import { EmptyState } from '@/components/ui/misc';
import PublicLayout from '@/layouts/public-layout';
import { formatMoney } from '@/lib/utils';

interface CourseDetail {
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
    certificates_enabled: boolean;
    self_enrollment: boolean;
    requires_key: boolean;
    category: string | null;
    instructor: { name: string; bio: string | null; image_url: string | null };
}

interface Props {
    course: CourseDetail;
    sections: OutlineSection[];
    lesson_count: number;
    viewer: {
        signed_in: boolean;
        enrollment_status: 'active' | 'completed' | 'suspended' | 'refunded' | 'cancelled' | null;
    };
}

function formatDuration(minutes: number) {
    if (minutes <= 0) return 'Self-paced';
    if (minutes < 60) return `${minutes} min`;
    const hours = Math.floor(minutes / 60);
    const rest = minutes % 60;
    return rest ? `${hours} h ${rest} min` : `${hours} h`;
}

export default function CatalogShow({ course, sections, lesson_count, viewer }: Props) {
    const free = course.price_cents === 0;
    const previewCount = sections.flatMap((section) => section.lessons).filter((lesson) => lesson.preview).length;

    return (
        <PublicLayout title={`${course.title} — Athenemy`}>
            <section className="bg-navy text-white">
                <div className="mx-auto grid max-w-6xl gap-10 px-4 py-12 sm:px-6 lg:grid-cols-[1fr_340px]">
                    <div>
                        <div className="flex flex-wrap items-center gap-2">
                            <Badge variant="gold">{course.level}</Badge>
                            {course.category ? (
                                <Badge variant="outline" className="border-white/30 text-white">
                                    {course.category}
                                </Badge>
                            ) : null}
                        </div>
                        <h1 className="mt-4 font-serif text-3xl font-semibold tracking-tight sm:text-4xl">
                            {course.title}
                        </h1>
                        {course.subtitle ? (
                            <p className="mt-3 max-w-3xl text-lg text-slate-300">{course.subtitle}</p>
                        ) : null}
                        <dl className="mt-6 flex flex-wrap gap-x-6 gap-y-2 text-sm text-slate-300">
                            <div className="flex items-center gap-1.5">
                                <dt className="sr-only">Duration</dt>
                                <Clock className="h-4 w-4 text-gold" aria-hidden="true" />
                                <dd>{formatDuration(course.duration_minutes)}</dd>
                            </div>
                            <div className="flex items-center gap-1.5">
                                <dt className="sr-only">Lessons</dt>
                                <BookOpen className="h-4 w-4 text-gold" aria-hidden="true" />
                                <dd>
                                    {lesson_count} {lesson_count === 1 ? 'lesson' : 'lessons'}
                                </dd>
                            </div>
                            {course.certificates_enabled ? (
                                <div className="flex items-center gap-1.5">
                                    <dt className="sr-only">Certificate</dt>
                                    <Award className="h-4 w-4 text-gold" aria-hidden="true" />
                                    <dd>Certificate of completion</dd>
                                </div>
                            ) : null}
                            <div className="flex items-center gap-1.5">
                                <dt>Instructor:</dt>
                                <dd className="font-medium text-white">{course.instructor.name}</dd>
                            </div>
                        </dl>
                    </div>

                    <Card className="h-fit text-card-foreground lg:sticky lg:top-6">
                        <CardHeader>
                            <CardTitle className="text-3xl">
                                {free ? 'Free' : formatMoney(course.price_cents, course.currency)}
                            </CardTitle>
                        </CardHeader>
                        <CardContent>
                            <EnrolPanel course={course} viewer={viewer} />
                        </CardContent>
                    </Card>
                </div>
            </section>

            <div className="mx-auto grid max-w-6xl gap-10 px-4 py-12 sm:px-6 lg:grid-cols-[1fr_340px]">
                <div className="flex flex-col gap-10">
                    {course.description ? (
                        <section aria-labelledby="about-heading">
                            <h2 id="about-heading" className="font-serif text-2xl font-semibold">
                                About this course
                            </h2>
                            <p className="mt-3 leading-7 whitespace-pre-line text-muted-foreground">
                                {course.description}
                            </p>
                        </section>
                    ) : null}

                    <section aria-labelledby="curriculum-heading">
                        <div className="flex items-end justify-between gap-4">
                            <h2 id="curriculum-heading" className="font-serif text-2xl font-semibold">
                                Curriculum
                            </h2>
                            {previewCount > 0 ? (
                                <p className="text-sm text-muted-foreground">
                                    {previewCount} free preview {previewCount === 1 ? 'lesson' : 'lessons'}
                                </p>
                            ) : null}
                        </div>
                        <div className="mt-4">
                            {sections.length === 0 ? (
                                <EmptyState
                                    icon={<LibraryBig className="h-8 w-8" />}
                                    title="Curriculum coming soon"
                                    description="The instructor hasn't published lessons for this course yet."
                                />
                            ) : (
                                <Curriculum
                                    sections={sections}
                                    courseSlug={course.slug}
                                    mode={
                                        viewer.enrollment_status === 'active' ||
                                        viewer.enrollment_status === 'completed'
                                            ? 'learner'
                                            : 'catalog'
                                    }
                                />
                            )}
                        </div>
                    </section>
                </div>

                <aside aria-labelledby="instructor-heading">
                    <Card>
                        <CardHeader>
                            <CardTitle id="instructor-heading">Your instructor</CardTitle>
                        </CardHeader>
                        <CardContent className="flex flex-col gap-3">
                            <div className="flex items-center gap-3">
                                {course.instructor.image_url ? (
                                    <img
                                        src={course.instructor.image_url}
                                        alt=""
                                        className="h-12 w-12 rounded-full object-cover"
                                    />
                                ) : (
                                    <div
                                        className="flex h-12 w-12 items-center justify-center rounded-full bg-navy font-semibold text-gold"
                                        aria-hidden="true"
                                    >
                                        {course.instructor.name.charAt(0)}
                                    </div>
                                )}
                                <span className="font-medium">{course.instructor.name}</span>
                            </div>
                            {course.instructor.bio ? (
                                <p className="text-sm text-muted-foreground">{course.instructor.bio}</p>
                            ) : null}
                        </CardContent>
                    </Card>
                </aside>
            </div>
        </PublicLayout>
    );
}

function EnrolPanel({ course, viewer }: Pick<Props, 'course' | 'viewer'>) {
    const enrolled = viewer.enrollment_status === 'active' || viewer.enrollment_status === 'completed';

    if (enrolled) {
        return (
            <div className="flex flex-col gap-3">
                <p className="flex items-center gap-2 text-sm text-muted-foreground">
                    <ListChecks className="h-4 w-4" aria-hidden="true" />
                    {viewer.enrollment_status === 'completed' ? "You've completed this course." : "You're enrolled."}
                </p>
                <LinkButton href={`/learn/${course.slug}`} size="lg" className="w-full">
                    {viewer.enrollment_status === 'completed' ? 'Review course' : 'Continue learning'}
                </LinkButton>
            </div>
        );
    }

    if (course.price_cents > 0) {
        return (
            <div className="flex flex-col gap-3">
                <LinkButton href={`/courses/${course.slug}/checkout`} size="lg" className="w-full">
                    <ShoppingCart className="h-4 w-4" aria-hidden="true" /> Buy course
                </LinkButton>
                <p className="text-center text-xs text-muted-foreground">Secure checkout. Lifetime access.</p>
            </div>
        );
    }

    if (!viewer.signed_in) {
        return (
            <div className="flex flex-col gap-3">
                <LinkButton href="/login" size="lg" className="w-full">
                    Log in to enrol
                </LinkButton>
                <LinkButton href="/register" variant="outline" className="w-full">
                    Create a free account
                </LinkButton>
            </div>
        );
    }

    if (!course.self_enrollment) {
        return (
            <p className="text-sm text-muted-foreground">
                Enrolment for this course is managed by your instructor or organisation.
            </p>
        );
    }

    return (
        <Form action={`/courses/${course.slug}/enrollment`} method="post" className="flex flex-col gap-3">
            {({ errors, processing }) => (
                <>
                    {course.requires_key ? (
                        <Field
                            label={
                                <span className="inline-flex items-center gap-1.5">
                                    <KeyRound className="h-3.5 w-3.5" aria-hidden="true" /> Enrolment key
                                </span>
                            }
                            htmlFor="enrollment_key"
                            error={errors.enrollment_key}
                            hint="Your instructor shares this key with invited learners."
                        >
                            <Input
                                id="enrollment_key"
                                name="enrollment_key"
                                autoComplete="off"
                                required
                                aria-invalid={Boolean(errors.enrollment_key)}
                            />
                        </Field>
                    ) : errors.enrollment_key ? (
                        <p role="alert" className="text-sm text-destructive">
                            {errors.enrollment_key}
                        </p>
                    ) : null}
                    <Button type="submit" size="lg" className="w-full" disabled={processing}>
                        {processing ? 'Enrolling…' : 'Enrol for free'}
                    </Button>
                </>
            )}
        </Form>
    );
}
