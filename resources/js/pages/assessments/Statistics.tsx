import { ArrowLeft, BarChart3 } from 'lucide-react';

import {
    manageUrl,
    questionTypeLabels,
    type AssessmentType,
    type CourseRef,
    type QuestionType,
} from '@/components/assessments/types';
import { LinkButton } from '@/components/ui/button';
import { EmptyState, PageHeader, Stat, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

interface QuestionStats {
    id: number;
    prompt: string;
    type: QuestionType;
    attempts: number;
    facility: number | null;
    standard_deviation: number | null;
    discrimination: number | null;
}

interface Props {
    course: CourseRef;
    assessment: { id: number; title: string; type: AssessmentType };
    report: {
        attempts: number;
        mean: number | null;
        median: number | null;
        standard_deviation: number | null;
        questions: QuestionStats[];
    };
}

const fmt = (value: number | null, suffix = '') => (value === null ? '—' : `${value}${suffix}`);

/** Low discrimination or extreme facility suggests a question worth reviewing. */
function flag(question: QuestionStats) {
    if (question.discrimination !== null && question.discrimination < 20) return 'Weak discrimination';
    if (question.facility !== null && question.facility > 95) return 'Very easy';
    if (question.facility !== null && question.facility < 10) return 'Very hard';
    return null;
}

export default function Statistics({ course, assessment, report }: Props) {
    return (
        <AppLayout title={`Statistics · ${assessment.title}`}>
            <LinkButton variant="ghost" href={manageUrl(course, `/assessments/${assessment.id}`)} className="mb-4">
                <ArrowLeft className="h-4 w-4" /> {assessment.title}
            </LinkButton>
            <PageHeader
                eyebrow={course.title}
                title="Question statistics"
                description="From each learner's first graded attempt. Facility is the average score on a question; discrimination is how well it separates stronger from weaker learners."
            />

            {report.attempts === 0 ? (
                <EmptyState
                    icon={<BarChart3 className="h-8 w-8" />}
                    title="No graded attempts yet"
                    description="Statistics appear once learners finish the quiz."
                />
            ) : (
                <div className="grid gap-6">
                    <div className="grid gap-4 sm:grid-cols-4">
                        <Stat label="First attempts" value={report.attempts} />
                        <Stat label="Mean score" value={fmt(report.mean, '%')} />
                        <Stat label="Median score" value={fmt(report.median, '%')} />
                        <Stat label="Standard deviation" value={fmt(report.standard_deviation)} />
                    </div>
                    <Table aria-label="Per-question statistics">
                        <thead>
                            <tr>
                                <Th>#</Th>
                                <Th>Question</Th>
                                <Th className="text-right">Attempts</Th>
                                <Th className="text-right">Facility</Th>
                                <Th className="text-right">SD</Th>
                                <Th className="text-right">Discrimination</Th>
                                <Th />
                            </tr>
                        </thead>
                        <tbody>
                            {report.questions.map((question, index) => (
                                <tr key={question.id}>
                                    <Td>{index + 1}</Td>
                                    <Td>
                                        <div className="line-clamp-2">{question.prompt}</div>
                                        <div className="text-xs text-muted-foreground">
                                            {questionTypeLabels[question.type]}
                                        </div>
                                    </Td>
                                    <Td className="text-right tabular-nums">{question.attempts}</Td>
                                    <Td className="text-right tabular-nums">{fmt(question.facility, '%')}</Td>
                                    <Td className="text-right tabular-nums">{fmt(question.standard_deviation)}</Td>
                                    <Td className="text-right tabular-nums">{fmt(question.discrimination, '%')}</Td>
                                    <Td className="text-xs text-amber-700 dark:text-amber-300">{flag(question)}</Td>
                                </tr>
                            ))}
                        </tbody>
                    </Table>
                </div>
            )}
        </AppLayout>
    );
}
