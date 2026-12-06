import { ArrowLeft, History } from 'lucide-react';

import { manageUrl, type CourseRef } from '@/components/assessments/types';
import { LinkButton } from '@/components/ui/button';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

export interface HistoryEntry {
    id: number;
    learner: string | null;
    user_id: number;
    item: string;
    action: string;
    old_score: number | null;
    new_score: number | null;
    actor: string | null;
    note: string | null;
    at: string;
}

const actionLabels: Record<string, string> = {
    graded: 'Graded',
    regraded: 'Regraded',
    moderated: 'Agreed by moderation',
    released: 'Released to learner',
    overridden: 'Overridden',
    override_cleared: 'Override cleared',
    locked: 'Locked',
};

export function HistoryTable({ history, showLearner = true }: { history: HistoryEntry[]; showLearner?: boolean }) {
    if (!history.length) {
        return (
            <EmptyState
                icon={<History className="h-8 w-8" />}
                title="No grade changes yet"
                description="Every grade, override and release is recorded here."
            />
        );
    }
    return (
        <Table aria-label="Grade history">
            <thead>
                <tr>
                    <Th>When</Th>
                    {showLearner ? <Th>Learner</Th> : null}
                    <Th>Item</Th>
                    <Th>Change</Th>
                    <Th className="text-right">From</Th>
                    <Th className="text-right">To</Th>
                    <Th>By</Th>
                </tr>
            </thead>
            <tbody>
                {history.map((row) => (
                    <tr key={row.id}>
                        <Td className="whitespace-nowrap">{formatDateTime(row.at)}</Td>
                        {showLearner ? <Td>{row.learner}</Td> : null}
                        <Td>{row.item}</Td>
                        <Td>
                            {actionLabels[row.action] ?? row.action}
                            {row.note ? <div className="text-xs text-muted-foreground">{row.note}</div> : null}
                        </Td>
                        <Td className="text-right tabular-nums">{row.old_score ?? '—'}</Td>
                        <Td className="text-right tabular-nums">{row.new_score ?? '—'}</Td>
                        <Td>{row.actor ?? 'System'}</Td>
                    </tr>
                ))}
            </tbody>
        </Table>
    );
}

export default function GradeHistory({
    course,
    history,
}: {
    course: { id: number; title: string; slug: string };
    history: HistoryEntry[];
}) {
    return (
        <AppLayout title={`Grade history · ${course.title}`} wide>
            <LinkButton variant="ghost" href={manageUrl(course as CourseRef, '/gradebook')} className="mb-4">
                <ArrowLeft className="h-4 w-4" /> Gradebook
            </LinkButton>
            <PageHeader
                eyebrow={course.title}
                title="Grade history"
                description="An audit trail of every grade change in this course, newest first."
            />
            <HistoryTable history={history} />
        </AppLayout>
    );
}
