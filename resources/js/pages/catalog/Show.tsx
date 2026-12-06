import { Form } from '@inertiajs/react';
import { Award, BookOpen, Clock, KeyRound, LibraryBig, ListChecks, ShoppingCart } from 'lucide-react';

import { Curriculum, type OutlineSection } from '@/components/learning/curriculum';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input } from '@/components/ui/form';
import { EmptyState } from '@/components/ui/misc';
import { useT } from '@/i18n';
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

function formatDuration(minutes: number, t: ReturnType<typeof useT>) {
    if (minutes <= 0) return t('catalog.self_paced');
    if (minutes < 60) return t('catalog.minutes', { minutes });
    const hours = Math.floor(minutes / 60);
    const rest = minutes % 60;
    return rest ? t('catalog.hours_minutes', { hours, minutes: rest }) : t('catalog.hours', { hours });
}

export default function CatalogShow({ course, sections, lesson_count, viewer }: Props) {
    const free = course.price_cents === 0;
    const previewCount = sections.flatMap((section) => section.lessons).filter((lesson) => lesson.preview).length;
    const t = useT();

    return (
        <PublicLayout title={`${course.title} — Athenemy`}>
            <section className="border-b">
                <div className="mx-auto grid max-w-6xl gap-10 px-4 pt-12 pb-14 sm:px-6 lg:grid-cols-[minmax(0,1fr)_340px] lg:gap-16 lg:pt-16">
                    <div>
                        <p className="flex flex-wrap items-center gap-x-2 text-sm text-muted-foreground">
                            <span className="capitalize">{course.level}</span>
                            {course.category ? (
                                <>
                                    <span aria-hidden="true">·</span>
                                    <span>{course.category}</span>
                                </>
                            ) : null}
                        </p>
                        <h1 className="mt-3 font-serif text-[2rem] leading-[1.15] font-semibold sm:text-[2.5rem]">
                            {course.title}
                        </h1>
                        {course.subtitle ? (
                            <p className="mt-4 max-w-2xl text-lg leading-relaxed text-muted-foreground">
                                {course.subtitle}
                            </p>
                        ) : null}
                        <dl className="mt-8 flex flex-wrap gap-x-6 gap-y-2 border-t pt-4 text-sm text-muted-foreground">
                            <div className="flex items-center gap-1.5">
                                <dt className="sr-only">{t('catalog.duration')}</dt>
                                <Clock className="h-4 w-4" aria-hidden="true" />
                                <dd>{formatDuration(course.duration_minutes, t)}</dd>
                            </div>
                            <div className="flex items-center gap-1.5">
                                <dt className="sr-only">{t('catalog.lessons')}</dt>
                                <BookOpen className="h-4 w-4" aria-hidden="true" />
                                <dd>
                                    {t(lesson_count === 1 ? 'catalog.lesson_one' : 'catalog.lesson_other', {
                                        count: lesson_count,
                                    })}
                                </dd>
                            </div>
                            {course.certificates_enabled ? (
                                <div className="flex items-center gap-1.5">
                                    <dt className="sr-only">{t('catalog.certificate')}</dt>
                                    <Award className="h-4 w-4 text-gold-ink" aria-hidden="true" />
                                    <dd>{t('catalog.certificate_of_completion')}</dd>
                                </div>
                            ) : null}
                            <div className="flex items-center gap-1.5">
                                <dt>{t('catalog.instructor_label')}</dt>
                                <dd className="font-medium text-foreground">{course.instructor.name}</dd>
                            </div>
                        </dl>
                    </div>

                    <Card className="h-fit lg:sticky lg:top-24">
                        <CardHeader>
                            <CardTitle className="text-4xl tabular-nums">
                                {free ? t('catalog.free') : formatMoney(course.price_cents, course.currency)}
                            </CardTitle>
                        </CardHeader>
                        <CardContent>
                            <EnrolPanel course={course} viewer={viewer} />
                        </CardContent>
                    </Card>
                </div>
            </section>

            <div className="mx-auto grid max-w-6xl gap-12 px-4 py-14 sm:px-6 lg:grid-cols-[minmax(0,1fr)_340px] lg:gap-16">
                <div className="flex flex-col gap-10">
                    {course.description ? (
                        <section aria-labelledby="about-heading">
                            <h2 id="about-heading" className="font-serif text-xl font-semibold">
                                {t('catalog.about_course')}
                            </h2>
                            <p className="mt-3 max-w-[65ch] leading-7 whitespace-pre-line text-foreground/85">
                                {course.description}
                            </p>
                        </section>
                    ) : null}

                    <section aria-labelledby="curriculum-heading">
                        <div className="flex items-end justify-between gap-4">
                            <h2 id="curriculum-heading" className="font-serif text-xl font-semibold">
                                {t('catalog.curriculum')}
                            </h2>
                            {previewCount > 0 ? (
                                <p className="text-sm text-muted-foreground">
                                    {t('catalog.previews', { count: previewCount })}
                                </p>
                            ) : null}
                        </div>
                        <div className="mt-4">
                            {sections.length === 0 ? (
                                <EmptyState
                                    icon={<LibraryBig className="h-8 w-8" />}
                                    title={t('catalog.curriculum_soon')}
                                    description={t('catalog.curriculum_soon_description')}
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
                    <div className="border-t pt-5">
                        <h2 id="instructor-heading" className="mb-4 font-serif text-lg font-semibold">
                            {t('catalog.your_instructor')}
                        </h2>
                        <div className="flex flex-col gap-3">
                            <div className="flex items-center gap-3">
                                {course.instructor.image_url ? (
                                    <img
                                        src={course.instructor.image_url}
                                        alt=""
                                        className="h-12 w-12 rounded-full object-cover"
                                    />
                                ) : (
                                    <div
                                        className="flex h-12 w-12 items-center justify-center rounded-full bg-navy font-serif text-lg text-navy-foreground"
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
                        </div>
                    </div>
                </aside>
            </div>
        </PublicLayout>
    );
}

function EnrolPanel({ course, viewer }: Pick<Props, 'course' | 'viewer'>) {
    const enrolled = viewer.enrollment_status === 'active' || viewer.enrollment_status === 'completed';
    const t = useT();

    if (enrolled) {
        return (
            <div className="flex flex-col gap-3">
                <p className="flex items-center gap-2 text-sm text-muted-foreground">
                    <ListChecks className="h-4 w-4" aria-hidden="true" />
                    {viewer.enrollment_status === 'completed' ? t('catalog.completed') : t('catalog.enrolled')}
                </p>
                <LinkButton href={`/learn/${course.slug}`} size="lg" className="w-full">
                    {viewer.enrollment_status === 'completed'
                        ? t('catalog.review_course')
                        : t('catalog.continue_learning')}
                </LinkButton>
            </div>
        );
    }

    if (course.price_cents > 0) {
        return (
            <div className="flex flex-col gap-3">
                <LinkButton href={`/courses/${course.slug}/checkout`} size="lg" className="w-full">
                    <ShoppingCart className="h-4 w-4" aria-hidden="true" /> {t('catalog.buy')}
                </LinkButton>
                <p className="text-center text-xs text-muted-foreground">{t('catalog.secure_checkout')}</p>
            </div>
        );
    }

    if (!viewer.signed_in) {
        return (
            <div className="flex flex-col gap-3">
                <LinkButton href="/login" size="lg" className="w-full">
                    {t('catalog.login_to_enrol')}
                </LinkButton>
                <LinkButton href="/register" variant="outline" className="w-full">
                    {t('catalog.create_free_account')}
                </LinkButton>
            </div>
        );
    }

    if (!course.self_enrollment) {
        return <p className="text-sm text-muted-foreground">{t('catalog.managed_enrolment')}</p>;
    }

    return (
        <Form action={`/courses/${course.slug}/enrollment`} method="post" className="flex flex-col gap-3">
            {({ errors, processing }) => (
                <>
                    {course.requires_key ? (
                        <Field
                            label={
                                <span className="inline-flex items-center gap-1.5">
                                    <KeyRound className="h-3.5 w-3.5" aria-hidden="true" /> {t('catalog.enrolment_key')}
                                </span>
                            }
                            htmlFor="enrollment_key"
                            error={errors.enrollment_key}
                            hint={t('catalog.enrolment_key_hint')}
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
                        {processing ? t('catalog.enrolling') : t('catalog.enrol_free')}
                    </Button>
                </>
            )}
        </Form>
    );
}
