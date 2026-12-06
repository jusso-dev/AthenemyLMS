import { Link, usePage } from '@inertiajs/react';
import { ArrowLeft } from 'lucide-react';

import { TabNav } from '@/components/ui/tab-nav';

export interface StructureCourse {
    id: number;
    title: string;
    slug: string;
    status: string;
    format: string;
    group_mode: 'none' | 'separate' | 'visible';
    group_mode_forced: boolean;
    starts_at: string | null;
}

/** Back link plus tabs for the course structure tools. */
export function StructureNav({ course }: { course: StructureCourse }) {
    const { url } = usePage();
    const base = `/dashboard/courses/${course.slug}`;
    const tabs = [
        { href: `${base}/completion`, label: 'Completion criteria' },
        { href: `${base}/completion-report`, label: 'Completion report' },
        { href: `${base}/groups`, label: 'Groups' },
    ];
    const path = url.split('?')[0];

    return (
        <div className="mb-6">
            <Link
                href={`${base}/curriculum`}
                className="mb-3 inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
            >
                <ArrowLeft className="h-4 w-4" aria-hidden="true" /> {course.title} · Curriculum
            </Link>
            <TabNav label="Course structure" items={tabs.map((tab) => ({ ...tab, active: path === tab.href }))} />
        </div>
    );
}
