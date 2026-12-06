import { ArrowRight, Award, BarChart3, ShieldCheck, Users } from 'lucide-react';

import { CourseCard, type CourseCardData } from '@/components/courses/course-card';
import { LinkButton } from '@/components/ui/button';
import PublicLayout from '@/layouts/public-layout';

const features = [
    {
        icon: Users,
        title: 'Organisations & roles',
        body: 'Workspaces, invitations, custom roles and audit logs for teams of any size.',
    },
    {
        icon: BarChart3,
        title: 'Gradebook & analytics',
        body: 'Quizzes, assignments, rubrics and live progress for every learner.',
    },
    {
        icon: Award,
        title: 'Verifiable certificates',
        body: 'Issue certificates on completion that anyone can verify publicly.',
    },
    {
        icon: ShieldCheck,
        title: 'Self-hosted & open',
        body: 'Runs on your own hardware. SCORM, public API and signed webhooks built in.',
    },
];

export default function Home({ featured }: { featured: CourseCardData[] }) {
    return (
        <PublicLayout title="Athenemy — Wisdom, structured into courses">
            <section className="bg-navy text-white">
                <div className="mx-auto grid max-w-6xl gap-10 px-4 py-20 sm:px-6 lg:grid-cols-[1.2fr_1fr] lg:items-center">
                    <div>
                        <p className="mb-3 text-sm font-medium tracking-wide text-gold uppercase">
                            Learning management, done calmly
                        </p>
                        <h1 className="font-serif text-4xl leading-tight font-semibold sm:text-5xl">
                            Wisdom, structured into courses.
                        </h1>
                        <p className="mt-4 max-w-xl text-lg text-slate-300">
                            Athenemy is a modern, self-hostable LMS for creators, schools and teams. Author courses,
                            assess learners, issue certificates and run your whole academy from one place.
                        </p>
                        <div className="mt-8 flex flex-wrap gap-3">
                            <LinkButton href="/register" variant="gold" size="lg">
                                Start free <ArrowRight className="h-4 w-4" />
                            </LinkButton>
                            <LinkButton
                                href="/courses"
                                size="lg"
                                variant="outline"
                                className="border-white/30 bg-transparent text-white hover:bg-white/10"
                            >
                                Browse courses
                            </LinkButton>
                        </div>
                    </div>
                    <div className="hidden justify-center lg:flex">
                        <img src="/athenemy-mark.svg" alt="" className="h-64 w-64 rounded-3xl" />
                    </div>
                </div>
            </section>

            <section className="mx-auto max-w-6xl px-4 py-16 sm:px-6">
                <div className="grid gap-6 sm:grid-cols-2 lg:grid-cols-4">
                    {features.map((f) => (
                        <div key={f.title} className="rounded-lg border bg-card p-5">
                            <f.icon className="h-6 w-6 text-gold" aria-hidden="true" />
                            <h2 className="mt-3 font-semibold">{f.title}</h2>
                            <p className="mt-1 text-sm text-muted-foreground">{f.body}</p>
                        </div>
                    ))}
                </div>
            </section>

            {featured.length > 0 ? (
                <section className="mx-auto max-w-6xl px-4 pb-20 sm:px-6">
                    <div className="mb-6 flex items-end justify-between">
                        <h2 className="font-serif text-2xl font-semibold">Featured courses</h2>
                        <LinkButton href="/courses" variant="link">
                            View all <ArrowRight className="h-4 w-4" />
                        </LinkButton>
                    </div>
                    <div className="grid gap-6 sm:grid-cols-2 lg:grid-cols-3">
                        {featured.map((course) => (
                            <CourseCard key={course.id} course={course} />
                        ))}
                    </div>
                </section>
            ) : null}
        </PublicLayout>
    );
}
