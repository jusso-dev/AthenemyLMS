import { Link, usePage } from '@inertiajs/react';

import { cn } from '@/lib/utils';

export interface CourseRef {
    id: number;
    title: string;
    slug: string;
}

/** Sub-navigation for a course's teaching tools. */
export function CourseManageTabs({ course }: { course: CourseRef }) {
    const { url } = usePage();
    const base = `/dashboard/courses/${course.slug}`;
    const tabs = [
        { href: `${base}/reports`, label: 'Reports' },
        { href: `${base}/packages`, label: 'SCORM packages' },
        { href: `${base}/cohorts`, label: 'Cohorts' },
        { href: `${base}/live-sessions`, label: 'Live sessions' },
        { href: `/learn/${course.slug}/discussions`, label: 'Discussions' },
    ];

    return (
        <nav aria-label="Course tools" className="mb-6 flex flex-wrap gap-1 border-b">
            {tabs.map((tab) => {
                const active = url.split('?')[0] === tab.href;
                return (
                    <Link
                        key={tab.href}
                        href={tab.href}
                        aria-current={active ? 'page' : undefined}
                        className={cn(
                            '-mb-px border-b-2 px-3 py-2 text-sm font-medium focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none',
                            active
                                ? 'border-gold text-foreground'
                                : 'border-transparent text-muted-foreground hover:text-foreground',
                        )}
                    >
                        {tab.label}
                    </Link>
                );
            })}
        </nav>
    );
}

/** Sub-navigation for a learner's community spaces in a course. */
export function CourseLearnTabs({ course }: { course: CourseRef }) {
    const { url } = usePage();
    const base = `/learn/${course.slug}`;
    const tabs = [
        { href: base, label: 'Course home' },
        { href: `${base}/discussions`, label: 'Discussions' },
        { href: `${base}/live-sessions`, label: 'Live sessions' },
        { href: `${base}/packages`, label: 'Interactive content' },
    ];

    return (
        <nav aria-label="Course spaces" className="mb-6 flex flex-wrap gap-1 border-b">
            {tabs.map((tab) => {
                const path = url.split('?')[0];
                const active = tab.href === base ? path === base : path.startsWith(tab.href);
                return (
                    <Link
                        key={tab.href}
                        href={tab.href}
                        aria-current={active ? 'page' : undefined}
                        className={cn(
                            '-mb-px border-b-2 px-3 py-2 text-sm font-medium focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none',
                            active
                                ? 'border-gold text-foreground'
                                : 'border-transparent text-muted-foreground hover:text-foreground',
                        )}
                    >
                        {tab.label}
                    </Link>
                );
            })}
        </nav>
    );
}

/** Converts an RFC 3339 instant to the value a `datetime-local` input expects, in local time. */
export function toLocalInput(value: string | null | undefined) {
    if (!value) return '';
    const date = new Date(value);
    const pad = (n: number) => String(n).padStart(2, '0');
    return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

/** Converts a `datetime-local` value back to an RFC 3339 instant with offset. */
export function fromLocalInput(value: FormDataEntryValue | null) {
    if (typeof value !== 'string' || value === '') return null;
    return new Date(value).toISOString().replace(/\.\d{3}Z$/, 'Z');
}
