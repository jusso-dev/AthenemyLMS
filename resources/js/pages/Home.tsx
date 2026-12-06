import { ArrowRight } from 'lucide-react';

import { CourseCard, type CourseCardData } from '@/components/courses/course-card';
import { LinkButton } from '@/components/ui/button';
import PublicLayout from '@/layouts/public-layout';

const capabilities = [
    {
        title: 'Organisations and roles',
        body: 'Workspaces, invitations, custom roles and an audit log, so each team sees only what it should.',
    },
    {
        title: 'Assessment and gradebook',
        body: 'Quizzes, assignments, rubrics, marking queues and a gradebook that shows every learner’s progress.',
    },
    {
        title: 'Verifiable certificates',
        body: 'Certificates and Open Badges issue on completion and can be checked by anyone with the link.',
    },
    {
        title: 'Yours to host',
        body: 'Runs on your own hardware, with SCORM, LTI 1.3, a public API and signed webhooks.',
    },
];

export default function Home({ featured }: { featured: CourseCardData[] }) {
    return (
        <PublicLayout title="Athenemy — Wisdom, structured into courses">
            <section className="border-b">
                <div className="mx-auto grid max-w-6xl gap-12 px-4 pt-16 pb-20 sm:px-6 lg:grid-cols-[minmax(0,1.45fr)_minmax(0,1fr)] lg:gap-20 lg:pt-24 lg:pb-28">
                    <div>
                        <h1 className="font-serif text-[2.25rem] leading-[1.1] font-semibold sm:text-[3.25rem] lg:text-[3.75rem]">
                            Wisdom, structured into courses.
                        </h1>
                        <p className="mt-6 max-w-xl text-lg leading-relaxed text-muted-foreground">
                            Athenemy is a self-hostable learning platform for schools, teams and independent teachers.
                            Write courses, assess learners and issue certificates from one quiet workspace.
                        </p>
                        <div className="mt-10 flex flex-wrap items-center gap-x-6 gap-y-3">
                            <LinkButton href="/register" size="lg">
                                Start free <ArrowRight aria-hidden="true" />
                            </LinkButton>
                            <LinkButton href="/courses" variant="link">
                                Browse the catalogue
                            </LinkButton>
                        </div>
                    </div>
                    <dl className="self-end border-t border-foreground/80 lg:mb-2">
                        {capabilities.map((item) => (
                            <div key={item.title} className="border-b py-4">
                                <dt className="font-medium">{item.title}</dt>
                                <dd className="mt-1 text-sm leading-relaxed text-muted-foreground">{item.body}</dd>
                            </div>
                        ))}
                    </dl>
                </div>
            </section>

            {featured.length > 0 ? (
                <section className="mx-auto max-w-6xl px-4 py-16 sm:px-6 lg:py-20">
                    <div className="mb-8 flex items-end justify-between gap-4">
                        <h2 className="font-serif text-2xl font-semibold">Featured courses</h2>
                        <LinkButton href="/courses" variant="link">
                            View all
                        </LinkButton>
                    </div>
                    <div className="grid gap-x-8 gap-y-10 sm:grid-cols-2 lg:grid-cols-3">
                        {featured.map((course) => (
                            <CourseCard key={course.id} course={course} />
                        ))}
                    </div>
                </section>
            ) : null}
        </PublicLayout>
    );
}
