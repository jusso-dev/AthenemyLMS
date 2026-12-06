import { Link } from '@inertiajs/react';

import { cn } from '@/lib/utils';

import { manageUrl, type CourseRef } from './types';

const tabs = [
    { key: 'assessments', label: 'Assessments', path: '/assessments' },
    { key: 'banks', label: 'Question banks', path: '/question-banks' },
    { key: 'grading', label: 'Grading queue', path: '/grading' },
    { key: 'gradebook', label: 'Gradebook', path: '/gradebook' },
    { key: 'scales', label: 'Scales & outcomes', path: '/grade-scales' },
] as const;

export type CourseTab = (typeof tabs)[number]['key'];

export function CourseTabs({ course, active }: { course: CourseRef; active: CourseTab }) {
    return (
        <nav aria-label="Assessment tools" className="mb-6 flex flex-wrap gap-1 border-b">
            {tabs.map((tab) => (
                <Link
                    key={tab.key}
                    href={manageUrl(course, tab.path)}
                    aria-current={tab.key === active ? 'page' : undefined}
                    className={cn(
                        '-mb-px border-b-2 px-3 py-2 text-sm font-medium transition-colors focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none',
                        tab.key === active
                            ? 'border-gold text-foreground'
                            : 'border-transparent text-muted-foreground hover:text-foreground',
                    )}
                >
                    {tab.label}
                </Link>
            ))}
        </nav>
    );
}
