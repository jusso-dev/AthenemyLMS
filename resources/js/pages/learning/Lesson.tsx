import { Form, Head, Link } from '@inertiajs/react';
import { ArrowLeft, ArrowRight, CalendarClock, CheckCircle2, Download, Eye, FileText } from 'lucide-react';
import type { ReactNode } from 'react';

import { Curriculum, type OutlineSection } from '@/components/learning/curriculum';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Progress } from '@/components/ui/misc';
import { useT } from '@/i18n';
import AppLayout from '@/layouts/app-layout';
import PublicLayout from '@/layouts/public-layout';
import { formatDateTime } from '@/lib/utils';

interface Props {
    course: { id: number; title: string; slug: string };
    lesson: {
        id: number;
        title: string;
        html: string;
        video: { kind: 'iframe' | 'video'; src: string; title: string } | null;
        duration_minutes: number;
        preview: boolean;
        completed: boolean;
        available_from: string | null;
        locked: boolean;
        manual_completion: boolean;
    };
    sections: OutlineSection[];
    resources: { id: number; title: string; url: string; file_type: string | null; file_size: number | null }[];
    previous: { id: number; title: string } | null;
    next: { id: number; title: string } | null;
    access: 'enrolled' | 'manager' | 'preview';
    progress: number;
}

function formatBytes(bytes: number | null) {
    if (!bytes) return null;
    const megabytes = bytes / 1024 / 1024;
    return megabytes >= 1
        ? `${megabytes.toFixed(megabytes >= 10 ? 0 : 1)} MB`
        : `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

export default function LessonPlayer(props: Props) {
    const { course, access } = props;
    const t = useT();

    if (access === 'preview') {
        return (
            <PublicLayout title={`${props.lesson.title} — ${course.title}`}>
                <div className="mx-auto max-w-6xl px-4 py-8 sm:px-6">
                    <div className="mb-6 flex flex-col gap-3 rounded-lg border border-gold/50 bg-accent p-4 sm:flex-row sm:items-center sm:justify-between">
                        <p className="flex items-center gap-2 text-sm">
                            <Eye className="h-4 w-4" aria-hidden="true" /> {t('learning.preview_of')}{' '}
                            <strong>{course.title}</strong>.
                        </p>
                        <LinkButton href={`/courses/${course.slug}`} size="sm">
                            {t('learning.enrol_to_unlock')}
                        </LinkButton>
                    </div>
                    <LessonBody {...props} />
                </div>
            </PublicLayout>
        );
    }

    return (
        <AppLayout title={`${props.lesson.title} — ${course.title}`}>
            <LessonBody {...props} />
        </AppLayout>
    );
}

function LessonBody({ course, lesson, sections, resources, previous, next, access, progress }: Props) {
    const learner = access === 'enrolled';
    const href = (id: number) => `/learn/${course.slug}/lessons/${id}`;
    const t = useT();

    return (
        <>
            <Head title={lesson.title} />
            <div className="mb-4">
                <Link
                    href={access === 'preview' ? `/courses/${course.slug}` : `/learn/${course.slug}`}
                    className="inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
                >
                    <ArrowLeft className="h-4 w-4" aria-hidden="true" /> {course.title}
                </Link>
            </div>

            <div className="grid gap-6 lg:grid-cols-[1fr_300px]">
                <article className="min-w-0" aria-labelledby="lesson-title">
                    <header className="mb-4 flex flex-col gap-2 sm:flex-row sm:items-start sm:justify-between">
                        <div>
                            <h1
                                id="lesson-title"
                                className="font-serif text-2xl font-semibold tracking-tight sm:text-3xl"
                            >
                                {lesson.title}
                            </h1>
                            {lesson.duration_minutes > 0 ? (
                                <p className="mt-1 text-sm text-muted-foreground">
                                    {t('catalog.minutes', { minutes: lesson.duration_minutes })}
                                </p>
                            ) : null}
                        </div>
                        {lesson.completed ? (
                            <span className="inline-flex shrink-0 items-center gap-1.5 rounded-md bg-emerald-100 px-2.5 py-1 text-sm font-medium text-emerald-800 dark:bg-emerald-950 dark:text-emerald-200">
                                <CheckCircle2 className="h-4 w-4" aria-hidden="true" /> {t('learning.completed')}
                            </span>
                        ) : null}
                    </header>

                    {lesson.locked ? (
                        <Card>
                            <CardContent className="flex items-center gap-3 p-6 text-sm">
                                <CalendarClock className="h-5 w-5 text-gold" aria-hidden="true" />
                                {t('learning.opens_at', { date: formatDateTime(lesson.available_from) })}
                            </CardContent>
                        </Card>
                    ) : (
                        <>
                            {lesson.video ? <VideoPlayer video={lesson.video} /> : null}
                            {lesson.html ? (
                                <div
                                    className="prose-lesson mt-6 max-w-none"
                                    dangerouslySetInnerHTML={{ __html: lesson.html }}
                                />
                            ) : !lesson.video ? (
                                <p className="text-muted-foreground">{t('learning.no_content')}</p>
                            ) : null}
                        </>
                    )}

                    {resources.length > 0 ? (
                        <section aria-labelledby="resources-heading" className="mt-8">
                            <h2 id="resources-heading" className="mb-3 font-semibold">
                                {t('learning.resources')}
                            </h2>
                            <ul className="flex flex-col gap-2">
                                {resources.map((resource) => (
                                    <li key={resource.id}>
                                        <a
                                            href={resource.url}
                                            target="_blank"
                                            rel="noopener noreferrer"
                                            className="flex items-center gap-3 rounded-md border bg-card px-3 py-2.5 text-sm hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
                                        >
                                            <FileText className="h-4 w-4 text-muted-foreground" aria-hidden="true" />
                                            <span className="flex-1">{resource.title}</span>
                                            {formatBytes(resource.file_size) ? (
                                                <span className="text-xs text-muted-foreground">
                                                    {formatBytes(resource.file_size)}
                                                </span>
                                            ) : null}
                                            <Download className="h-4 w-4 text-muted-foreground" aria-hidden="true" />
                                            <span className="sr-only">{t('common.new_tab')}</span>
                                        </a>
                                    </li>
                                ))}
                            </ul>
                        </section>
                    ) : null}

                    <footer className="mt-10 flex flex-col gap-4 border-t pt-6">
                        {learner && !lesson.completed && !lesson.locked && lesson.manual_completion ? (
                            <Form
                                action={`/learn/${course.slug}/lessons/${lesson.id}/completion`}
                                method="post"
                                options={{ preserveScroll: true }}
                            >
                                {({ processing }) => (
                                    <Button
                                        type="submit"
                                        variant="gold"
                                        size="lg"
                                        disabled={processing}
                                        className="w-full sm:w-auto"
                                    >
                                        <CheckCircle2 className="h-4 w-4" aria-hidden="true" />
                                        {processing ? t('common.saving') : t('learning.mark_complete')}
                                    </Button>
                                )}
                            </Form>
                        ) : null}
                        <nav
                            aria-label={t('learning.lesson_navigation')}
                            className="flex flex-col gap-2 sm:flex-row sm:justify-between"
                        >
                            {previous ? (
                                <NavLink
                                    href={href(previous.id)}
                                    direction={t('learning.previous')}
                                    title={previous.title}
                                    icon={<ArrowLeft className="h-4 w-4" aria-hidden="true" />}
                                />
                            ) : (
                                <span />
                            )}
                            {next ? (
                                <NavLink
                                    href={href(next.id)}
                                    direction={t('learning.next')}
                                    title={next.title}
                                    icon={<ArrowRight className="h-4 w-4" aria-hidden="true" />}
                                    trailing
                                />
                            ) : learner ? (
                                <LinkButton href={`/learn/${course.slug}`} variant="outline">
                                    {t('learning.back_to_course')}
                                </LinkButton>
                            ) : null}
                        </nav>
                    </footer>
                </article>

                <aside aria-label={t('learning.contents')} className="lg:sticky lg:top-6 lg:self-start">
                    <Card>
                        <CardHeader className="pb-3">
                            <CardTitle className="text-base">{t('learning.contents')}</CardTitle>
                            {learner ? (
                                <div className="flex items-center gap-2">
                                    <Progress value={progress} label={t('learning.course_progress')} />
                                    <span className="text-xs text-muted-foreground tabular-nums">{progress}%</span>
                                </div>
                            ) : null}
                        </CardHeader>
                        <CardContent className="max-h-[70vh] overflow-y-auto">
                            <Curriculum
                                sections={sections}
                                courseSlug={course.slug}
                                mode={access === 'preview' ? 'preview' : 'learner'}
                                currentLessonId={lesson.id}
                                compact
                            />
                        </CardContent>
                    </Card>
                </aside>
            </div>
        </>
    );
}

function VideoPlayer({ video }: { video: NonNullable<Props['lesson']['video']> }) {
    return (
        <div className="aspect-video overflow-hidden rounded-lg border bg-black">
            {video.kind === 'iframe' ? (
                <iframe
                    src={video.src}
                    title={video.title}
                    className="h-full w-full"
                    allow="accelerometer; clipboard-write; encrypted-media; gyroscope; picture-in-picture; fullscreen"
                    referrerPolicy="strict-origin-when-cross-origin"
                    sandbox="allow-scripts allow-same-origin allow-presentation allow-popups"
                    allowFullScreen
                    loading="lazy"
                />
            ) : (
                <video src={video.src} controls preload="metadata" className="h-full w-full" aria-label={video.title} />
            )}
        </div>
    );
}

function NavLink({
    href,
    direction,
    title,
    icon,
    trailing = false,
}: {
    href: string;
    direction: string;
    title: string;
    icon: ReactNode;
    trailing?: boolean;
}) {
    return (
        <Link
            href={href}
            className={`flex items-center gap-3 rounded-md border bg-card px-4 py-3 text-sm hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none sm:max-w-[48%] ${trailing ? 'sm:ml-auto sm:flex-row-reverse sm:text-right' : ''}`}
        >
            {icon}
            <span className="min-w-0">
                <span className="block text-xs text-muted-foreground">{direction}</span>
                <span className="block truncate font-medium">{title}</span>
            </span>
        </Link>
    );
}
