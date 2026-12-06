import { usePage } from '@inertiajs/react';

import { TabNav } from '@/components/ui/tab-nav';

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
        <TabNav
            label="Course tools"
            className="mb-6"
            items={tabs.map((tab) => ({ ...tab, active: url.split('?')[0] === tab.href }))}
        />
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
        <TabNav
            label="Course spaces"
            className="mb-6"
            items={tabs.map((tab) => {
                const path = url.split('?')[0];
                return { ...tab, active: tab.href === base ? path === base : path.startsWith(tab.href) };
            })}
        />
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
