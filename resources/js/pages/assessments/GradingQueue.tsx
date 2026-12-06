import { Link, router } from '@inertiajs/react';
import { EyeOff, Inbox, Users } from 'lucide-react';
import { useState } from 'react';

import { Pagination, type Paginator } from '@/components/analytics/pagination';
import { CourseTabs } from '@/components/assessments/course-tabs';
import {
    assessmentTypeLabels,
    manageUrl,
    statusLabels,
    workflowLabels,
    type AssessmentType,
    type CourseRef,
    type SubmissionStatus,
    type WorkflowState,
} from '@/components/assessments/types';
import { Badge } from '@/components/ui/badge';
import { Button, LinkButton } from '@/components/ui/button';
import { Checkbox, Select } from '@/components/ui/form';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface Row {
    id: number;
    learner: { id: number | null; name: string; email: string | null; blind: boolean };
    assessment: { id: number; title: string; type: AssessmentType; marking_workflow: boolean };
    attempt_number: number;
    status: SubmissionStatus;
    workflow_state: WorkflowState;
    score: number | null;
    late_minutes: number;
    team: boolean;
    markers: { id: number; name: string | null; marked: boolean }[];
    submitted_at: string;
}

interface Props {
    course: CourseRef;
    submissions: Paginator<Row>;
    showing_all: boolean;
    filters: { assessment: number | null; state: WorkflowState | null; mine: boolean };
    assessments: { id: number; title: string; marking_workflow: boolean; blind: boolean; blind_marking: boolean }[];
    states: { value: WorkflowState; label: string }[];
    staff: { id: number; name: string }[];
    can_release: boolean;
    can_allocate: boolean;
}

type BulkAction = 'set_state' | 'release' | 'allocate' | 'unallocate' | 'reopen';

export default function GradingQueue({
    course,
    submissions,
    showing_all,
    filters,
    assessments,
    states,
    staff,
    can_release,
    can_allocate,
}: Props) {
    const [selected, setSelected] = useState<number[]>([]);
    const [action, setAction] = useState<BulkAction>('set_state');
    const [state, setState] = useState<WorkflowState>('in_review');
    const [marker, setMarker] = useState<string>(staff[0]?.id.toString() ?? '');
    const [busy, setBusy] = useState(false);

    function filter(patch: Partial<Props['filters']> & { all?: boolean }) {
        const next = { ...filters, all: showing_all, ...patch };
        router.get(
            manageUrl(course, '/grading'),
            {
                assessment: next.assessment ?? undefined,
                state: next.state ?? undefined,
                mine: next.mine ? 1 : undefined,
                all: next.all ? 1 : undefined,
            },
            { preserveScroll: true },
        );
    }

    function apply() {
        setBusy(true);
        router.post(
            manageUrl(course, '/grading-actions'),
            {
                action,
                submission_ids: selected,
                state: action === 'set_state' ? state : null,
                marker_id: action === 'allocate' || action === 'unallocate' ? Number(marker) : null,
            },
            {
                preserveScroll: true,
                onSuccess: () => setSelected([]),
                onFinish: () => setBusy(false),
            },
        );
    }

    const allOnPage = submissions.data.map((row) => row.id);
    const chosenAssessment = assessments.find((assessment) => assessment.id === filters.assessment);

    return (
        <AppLayout title={`Grading · ${course.title}`} wide>
            <PageHeader
                eyebrow={course.title}
                title="Grading queue"
                description="Submissions waiting for marking, oldest first. Filter by workflow state to moderate and release in bulk."
                actions={
                    <LinkButton variant="outline" href={manageUrl(course, showing_all ? '/grading' : '/grading?all=1')}>
                        {showing_all ? 'Show only ungraded' : 'Show all submissions'}
                    </LinkButton>
                }
            />
            <CourseTabs course={course} active="grading" />

            <div className="mb-4 flex flex-wrap items-end gap-3" role="group" aria-label="Filters">
                <label className="grid gap-1 text-sm">
                    <span className="text-muted-foreground">Assessment</span>
                    <Select
                        className="w-56"
                        value={filters.assessment ?? ''}
                        onChange={(e) => filter({ assessment: e.target.value ? Number(e.target.value) : null })}
                    >
                        <option value="">All assessments</option>
                        {assessments.map((assessment) => (
                            <option key={assessment.id} value={assessment.id}>
                                {assessment.title}
                            </option>
                        ))}
                    </Select>
                </label>
                <label className="grid gap-1 text-sm">
                    <span className="text-muted-foreground">Workflow state</span>
                    <Select
                        className="w-48"
                        value={filters.state ?? ''}
                        onChange={(e) => filter({ state: (e.target.value || null) as WorkflowState | null })}
                    >
                        <option value="">Any state</option>
                        {states.map((option) => (
                            <option key={option.value} value={option.value}>
                                {option.label}
                            </option>
                        ))}
                    </Select>
                </label>
                <Checkbox
                    label="Only my allocations"
                    checked={filters.mine}
                    onChange={(e) => filter({ mine: e.target.checked })}
                />
                {chosenAssessment?.blind && can_release ? (
                    <Button
                        variant="outline"
                        onClick={() => {
                            if (
                                window.confirm('Reveal learner identities for this assessment? This cannot be undone.')
                            ) {
                                router.post(
                                    manageUrl(course, `/assessments/${chosenAssessment.id}/identity-reveal`),
                                    {},
                                    { preserveScroll: true },
                                );
                            }
                        }}
                    >
                        <EyeOff className="h-4 w-4" /> Reveal identities
                    </Button>
                ) : null}
            </div>

            {submissions.data.length === 0 ? (
                <EmptyState
                    icon={<Inbox className="h-8 w-8" />}
                    title="All caught up"
                    description="Nothing matches these filters."
                />
            ) : (
                <>
                    <div
                        className="mb-3 flex flex-wrap items-end gap-2 rounded-md border bg-muted/40 p-3"
                        role="group"
                        aria-label="Bulk actions"
                    >
                        <span className="self-center text-sm text-muted-foreground">{selected.length} selected</span>
                        <Select
                            aria-label="Bulk action"
                            className="w-48"
                            value={action}
                            onChange={(e) => setAction(e.target.value as BulkAction)}
                        >
                            <option value="set_state">Set workflow state</option>
                            {can_release ? <option value="release">Release marks</option> : null}
                            {can_allocate ? <option value="allocate">Allocate marker</option> : null}
                            {can_allocate ? <option value="unallocate">Remove marker</option> : null}
                            <option value="reopen">Reopen for another attempt</option>
                        </Select>
                        {action === 'set_state' ? (
                            <Select
                                aria-label="New state"
                                className="w-48"
                                value={state}
                                onChange={(e) => setState(e.target.value as WorkflowState)}
                            >
                                {states
                                    .filter((option) => can_release || option.value !== 'released')
                                    .map((option) => (
                                        <option key={option.value} value={option.value}>
                                            {option.label}
                                        </option>
                                    ))}
                            </Select>
                        ) : null}
                        {action === 'allocate' || action === 'unallocate' ? (
                            <Select
                                aria-label="Marker"
                                className="w-48"
                                value={marker}
                                onChange={(e) => setMarker(e.target.value)}
                            >
                                {staff.map((person) => (
                                    <option key={person.id} value={person.id}>
                                        {person.name}
                                    </option>
                                ))}
                            </Select>
                        ) : null}
                        <Button disabled={!selected.length || busy} onClick={apply}>
                            Apply
                        </Button>
                    </div>
                    <Table>
                        <thead>
                            <tr>
                                <Th className="w-8">
                                    <input
                                        type="checkbox"
                                        aria-label="Select all on this page"
                                        className="h-4 w-4 accent-[var(--primary)]"
                                        checked={selected.length > 0 && allOnPage.every((id) => selected.includes(id))}
                                        onChange={(e) => setSelected(e.target.checked ? allOnPage : [])}
                                    />
                                </Th>
                                <Th>Learner</Th>
                                <Th>Assessment</Th>
                                <Th>Submitted</Th>
                                <Th>Status</Th>
                                <Th>Markers</Th>
                                <Th />
                            </tr>
                        </thead>
                        <tbody>
                            {submissions.data.map((row) => (
                                <tr key={row.id}>
                                    <Td>
                                        <input
                                            type="checkbox"
                                            aria-label={`Select ${row.learner.name}`}
                                            className="h-4 w-4 accent-[var(--primary)]"
                                            checked={selected.includes(row.id)}
                                            onChange={(e) =>
                                                setSelected(
                                                    e.target.checked
                                                        ? [...selected, row.id]
                                                        : selected.filter((id) => id !== row.id),
                                                )
                                            }
                                        />
                                    </Td>
                                    <Td>
                                        <div className="flex items-center gap-1 font-medium">
                                            {row.learner.blind ? (
                                                <EyeOff
                                                    className="h-3.5 w-3.5 text-muted-foreground"
                                                    aria-hidden="true"
                                                />
                                            ) : null}
                                            {row.learner.name}
                                            {row.team ? (
                                                <Users
                                                    className="h-3.5 w-3.5 text-muted-foreground"
                                                    aria-label="Team"
                                                />
                                            ) : null}
                                        </div>
                                        {row.learner.email ? (
                                            <div className="text-xs text-muted-foreground">{row.learner.email}</div>
                                        ) : null}
                                    </Td>
                                    <Td>
                                        <div>{row.assessment.title}</div>
                                        <div className="text-xs text-muted-foreground">
                                            {assessmentTypeLabels[row.assessment.type]} · attempt {row.attempt_number}
                                        </div>
                                    </Td>
                                    <Td>
                                        {formatDateTime(row.submitted_at)}
                                        {row.late_minutes > 0 ? (
                                            <div className="text-xs text-red-700 dark:text-red-300">Late</div>
                                        ) : null}
                                    </Td>
                                    <Td>
                                        <Badge variant={row.status === 'submitted' ? 'warning' : 'secondary'}>
                                            {row.assessment.marking_workflow
                                                ? workflowLabels[row.workflow_state]
                                                : statusLabels[row.status]}
                                        </Badge>
                                        {row.score !== null ? (
                                            <span className="ml-2 tabular-nums">{row.score}%</span>
                                        ) : null}
                                    </Td>
                                    <Td className="text-xs text-muted-foreground">
                                        {row.markers.length
                                            ? row.markers
                                                  .map((m) => `${m.name ?? 'Marker'}${m.marked ? ' ✓' : ''}`)
                                                  .join(', ')
                                            : '—'}
                                    </Td>
                                    <Td className="text-right">
                                        <Link
                                            href={manageUrl(course, `/grading/${row.id}`)}
                                            className="font-medium text-primary hover:underline"
                                        >
                                            {row.status === 'submitted' ? 'Grade' : 'Review'}
                                        </Link>
                                    </Td>
                                </tr>
                            ))}
                        </tbody>
                    </Table>
                </>
            )}
            <Pagination links={submissions.links} label="Submission pages" />
        </AppLayout>
    );
}
