import { Link, usePage } from '@inertiajs/react';
import { Award, CheckSquare, ListTree, Network, Settings, Users, UsersRound } from 'lucide-react';

import { Badge } from '@/components/ui/badge';
import { cn } from '@/lib/utils';

import type { CourseStatus } from './types';

const statusLabel: Record<CourseStatus, { label: string; variant: 'secondary' | 'success' | 'warning' }> = {
    draft: { label: 'Draft', variant: 'secondary' },
    published: { label: 'Published', variant: 'success' },
    archived: { label: 'Archived', variant: 'warning' },
};

export function StatusBadge({ status }: { status: CourseStatus }) {
    const { label, variant } = statusLabel[status];
    return <Badge variant={variant}>{label}</Badge>;
}

export function CourseNav({ course }: { course: { slug: string; title: string; status: CourseStatus } }) {
    const { url } = usePage();
    const base = `/dashboard/courses/${course.slug}`;
    const tabs = [
        { href: `${base}/edit`, label: 'Settings', icon: Settings, match: '/edit' },
        { href: `${base}/curriculum`, label: 'Curriculum', icon: ListTree, match: ['/curriculum', '/lessons/'] },
        { href: `${base}/participants`, label: 'Participants', icon: Users, match: '/participants' },
        { href: `${base}/badges`, label: 'Badges', icon: Award, match: '/badges' },
        { href: `${base}/competencies`, label: 'Competencies', icon: Network, match: '/competencies' },
        { href: `${base}/groups`, label: 'Groups', icon: UsersRound, match: '/groups' },
        {
            href: `${base}/completion-report`,
            label: 'Completion',
            icon: CheckSquare,
            match: ['/completion-report', '/completion'],
        },
    ];
    const path = url.split('?')[0];

    return (
        <div className="mb-6">
            <div className="mb-3 flex flex-wrap items-center gap-2 text-sm text-muted-foreground">
                <Link href="/dashboard/courses" className="hover:text-foreground hover:underline">
                    Courses
                </Link>
                <span aria-hidden="true">/</span>
                <span className="truncate font-medium text-foreground">{course.title}</span>
                <StatusBadge status={course.status} />
            </div>
            <nav aria-label="Course management" className="flex gap-1 overflow-x-auto border-b">
                {tabs.map((tab) => {
                    const matches = Array.isArray(tab.match) ? tab.match : [tab.match];
                    const active = matches.some((part) => path.startsWith(base) && path.includes(part));
                    return (
                        <Link
                            key={tab.href}
                            href={tab.href}
                            aria-current={active ? 'page' : undefined}
                            className={cn(
                                '-mb-px flex items-center gap-2 border-b-2 border-transparent px-3 py-2 text-sm font-medium text-muted-foreground hover:text-foreground',
                                active && 'border-gold text-foreground',
                            )}
                        >
                            <tab.icon className="h-4 w-4" aria-hidden="true" />
                            {tab.label}
                        </Link>
                    );
                })}
            </nav>
        </div>
    );
}
