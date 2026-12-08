import { TabNav } from '@/components/ui/tab-nav';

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
        <TabNav
            label="Assessment tools"
            className="mb-6"
            items={tabs.map((tab) => ({
                href: manageUrl(course, tab.path),
                label: tab.label,
                active: tab.key === active,
            }))}
        />
    );
}
