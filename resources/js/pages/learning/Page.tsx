import { Link, router } from '@inertiajs/react';
import { ArrowLeft, CheckCircle2 } from 'lucide-react';

import { Curriculum, type OutlineActivity, type OutlineSection } from '@/components/learning/curriculum';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import AppLayout from '@/layouts/app-layout';

interface Props {
    course: { id: number; title: string; slug: string };
    page: { id: number; title: string; intro: string | null; html: string };
    activity: OutlineActivity | null;
    sections: OutlineSection[];
    learner: boolean;
}

export default function LearnPage({ course, page, activity, sections, learner }: Props) {
    const manual = learner && activity?.tracked && activity.manual;

    return (
        <AppLayout title={`${page.title} — ${course.title}`}>
            <div className="mb-4">
                <Link
                    href={`/learn/${course.slug}`}
                    className="inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
                >
                    <ArrowLeft className="h-4 w-4" aria-hidden="true" /> {course.title}
                </Link>
            </div>
            <div className="grid gap-6 lg:grid-cols-[1fr_300px]">
                <article className="min-w-0" aria-labelledby="page-title">
                    <header className="mb-4 flex flex-col gap-2 sm:flex-row sm:items-start sm:justify-between">
                        <h1 id="page-title" className="font-serif text-2xl font-semibold tracking-tight sm:text-3xl">
                            {page.title}
                        </h1>
                        {activity?.completed ? (
                            <span className="inline-flex shrink-0 items-center gap-1.5 rounded-md bg-emerald-100 px-2.5 py-1 text-sm font-medium text-emerald-800">
                                <CheckCircle2 className="h-4 w-4" aria-hidden="true" /> Completed
                            </span>
                        ) : null}
                    </header>
                    {page.intro ? <p className="mb-4 text-muted-foreground">{page.intro}</p> : null}
                    <div className="prose-lesson max-w-none" dangerouslySetInnerHTML={{ __html: page.html }} />
                    {manual && !activity?.completed ? (
                        <footer className="mt-10 border-t pt-6">
                            <Button
                                variant="gold"
                                size="lg"
                                onClick={() =>
                                    router.post(
                                        `/learn/${course.slug}/activities/${activity!.id}/completion`,
                                        {},
                                        {
                                            preserveScroll: true,
                                        },
                                    )
                                }
                            >
                                <CheckCircle2 className="h-4 w-4" aria-hidden="true" /> Mark as done
                            </Button>
                        </footer>
                    ) : null}
                </article>
                <aside>
                    <Card>
                        <CardHeader>
                            <CardTitle className="text-base">Course outline</CardTitle>
                        </CardHeader>
                        <CardContent className="max-h-[70vh] overflow-y-auto">
                            <Curriculum sections={sections} courseSlug={course.slug} mode="learner" compact />
                        </CardContent>
                    </Card>
                </aside>
            </div>
        </AppLayout>
    );
}
