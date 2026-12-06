import { Link } from '@inertiajs/react';
import { ArrowLeft, Check, Download, Lock, X } from 'lucide-react';

import { RichAnswerInput } from '@/components/assessments/answer-inputs';
import { PdfAnnotator } from '@/components/assessments/pdf-annotator';
import {
    learnUrl,
    optionList,
    statusLabels,
    type Answer,
    type AssessmentType,
    type CourseRef,
    type FeedbackMode,
    type QuestionOptions,
    type QuestionType,
    type SubmissionFile,
} from '@/components/assessments/types';
import { Badge } from '@/components/ui/badge';
import { LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { cn, formatDateTime } from '@/lib/utils';

import type { HistoryRow } from './Intro';

interface ReviewItem {
    id: number;
    type: QuestionType;
    prompt: string;
    options: QuestionOptions;
    points: number;
    answer: Answer | null;
    earned?: number | null;
    correct?: boolean | null;
    correct_answers?: Array<number | string | null>;
    explanation?: string | null;
}

interface Props {
    course: CourseRef;
    assessment: {
        id: number;
        title: string;
        type: AssessmentType;
        passing_score: number;
        feedback_mode: FeedbackMode;
        closes_at: string | null;
    };
    submission: {
        summary: HistoryRow;
        response_text: string | null;
        has_file: boolean;
        feedback: string | null;
        graded_at: string | null;
        released: boolean;
        late_minutes: number;
        late_penalty: number | null;
        scale_label: string | null;
    };
    files: SubmissionFile[];
    feedback_files: SubmissionFile[];
    visibility: { correctness: boolean; marks: boolean; feedback: boolean; answer: boolean };
    answers_visible: boolean;
    review: ReviewItem[];
    rubric: { id: number; title: string; points: number; awarded: number | null }[];
}

function withheldMessage(mode: FeedbackMode, closesAt: string | null, status: string) {
    if (status === 'submitted')
        return "Your work is with your teacher. You'll see your mark and feedback once they're released.";
    if (mode === 'after_close')
        return `Results are released after the assessment closes${closesAt ? ` on ${formatDateTime(closesAt)}` : ''}.`;
    if (mode === 'after_passing') return 'Detailed results are shown once you pass.';
    return 'Your teacher has chosen not to show results for this assessment.';
}

export default function Result({
    course,
    assessment,
    submission,
    files,
    feedback_files,
    visibility,
    answers_visible,
    review,
    rubric,
}: Props) {
    const { summary } = submission;
    const fileUrl = (id: number, suffix = '') => `/learn/${course.slug}/assessment-files/${id}${suffix}`;

    return (
        <AppLayout title={`${assessment.title} — result`}>
            <Link
                href={learnUrl(course, assessment.id)}
                className="mb-4 inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
            >
                <ArrowLeft className="h-4 w-4" /> Back to {assessment.title}
            </Link>
            <PageHeader
                eyebrow={`Attempt ${summary.attempt_number} · ${statusLabels[summary.status]}`}
                title={assessment.title}
            />

            <div className="grid max-w-3xl gap-6">
                <Card>
                    <CardContent className="flex flex-col gap-4 pt-6 sm:flex-row sm:items-center sm:justify-between">
                        {summary.result_visible && summary.score !== null ? (
                            <div className="flex items-center gap-4">
                                <div className="text-4xl font-semibold tabular-nums" data-testid="result-score">
                                    {submission.scale_label ?? `${summary.score}%`}
                                </div>
                                <div className="grid gap-1">
                                    <Badge variant={summary.passed ? 'success' : 'destructive'}>
                                        {summary.passed ? 'Passed' : 'Not passed'}
                                    </Badge>
                                    <span className="text-xs text-muted-foreground">
                                        Pass mark {assessment.passing_score}%
                                        {submission.late_penalty ? ` · late penalty −${submission.late_penalty}` : ''}
                                    </span>
                                </div>
                            </div>
                        ) : (
                            <p className="flex items-center gap-2 text-sm text-muted-foreground">
                                <Lock className="h-4 w-4" aria-hidden="true" />
                                {withheldMessage(assessment.feedback_mode, assessment.closes_at, summary.status)}
                            </p>
                        )}
                        <LinkButton variant="outline" href={learnUrl(course, assessment.id)}>
                            Attempts overview
                        </LinkButton>
                    </CardContent>
                </Card>

                {submission.feedback ? (
                    <Card>
                        <CardHeader>
                            <CardTitle>Teacher feedback</CardTitle>
                        </CardHeader>
                        <CardContent className="text-sm whitespace-pre-wrap">{submission.feedback}</CardContent>
                    </Card>
                ) : null}

                {rubric.length ? (
                    <Card>
                        <CardHeader>
                            <CardTitle>Rubric</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-2">
                            {rubric.map((criterion) => (
                                <div key={criterion.id} className="flex items-center justify-between text-sm">
                                    <span>{criterion.title}</span>
                                    <span className="tabular-nums">
                                        {criterion.awarded ?? '—'} / {criterion.points}
                                    </span>
                                </div>
                            ))}
                        </CardContent>
                    </Card>
                ) : null}

                {feedback_files.length ? (
                    <Card>
                        <CardHeader>
                            <CardTitle>Feedback files</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-3 text-sm">
                            {feedback_files.map((file) => (
                                <div key={file.id} className="grid gap-1">
                                    <a className="text-primary hover:underline" href={fileUrl(file.id)}>
                                        {file.name}
                                    </a>
                                    {file.media === 'audio' ? (
                                        <audio controls src={fileUrl(file.id)} className="w-full" />
                                    ) : null}
                                    {file.media === 'video' ? (
                                        <video controls src={fileUrl(file.id)} className="w-full rounded" />
                                    ) : null}
                                </div>
                            ))}
                        </CardContent>
                    </Card>
                ) : null}

                {visibility.feedback
                    ? files
                          .filter((file) => file.is_pdf && file.annotated)
                          .map((file) => (
                              <Card key={file.id}>
                                  <CardHeader className="flex flex-row items-center justify-between gap-2">
                                      <CardTitle>Annotated feedback on {file.name}</CardTitle>
                                      <a
                                          className="inline-flex items-center gap-1 text-sm text-primary hover:underline"
                                          href={fileUrl(file.id, '/annotated')}
                                      >
                                          <Download className="h-4 w-4" /> Download annotated PDF
                                      </a>
                                  </CardHeader>
                                  <CardContent>
                                      <PdfAnnotator
                                          fileUrl={fileUrl(file.id)}
                                          initial={file.annotations}
                                          editable={false}
                                      />
                                  </CardContent>
                              </Card>
                          ))
                    : null}

                {submission.response_text || submission.has_file || files.length ? (
                    <Card>
                        <CardHeader>
                            <CardTitle>Your submission</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-3 text-sm">
                            {submission.response_text ? (
                                <p className="whitespace-pre-wrap">{submission.response_text}</p>
                            ) : null}
                            {files.map((file) => (
                                <a key={file.id} className="text-primary hover:underline" href={fileUrl(file.id)}>
                                    {file.name}
                                </a>
                            ))}
                            {submission.has_file && files.length === 0 ? (
                                <a
                                    className="text-primary hover:underline"
                                    href={`/dashboard/courses/${course.slug}/submissions/${summary.id}/file`}
                                >
                                    Download your file
                                </a>
                            ) : null}
                        </CardContent>
                    </Card>
                ) : null}

                {review.length ? (
                    <section aria-labelledby="review-heading" className="grid gap-3">
                        <h2 id="review-heading" className="text-lg font-semibold">
                            Your answers
                        </h2>
                        {review.map((item, index) => (
                            <ReviewCard key={item.id} item={item} index={index} answersVisible={answers_visible} />
                        ))}
                    </section>
                ) : null}
            </div>
        </AppLayout>
    );
}

function ReviewCard({ item, index, answersVisible }: { item: ReviewItem; index: number; answersVisible: boolean }) {
    const chosen = new Set(
        (Array.isArray(item.answer) ? item.answer : item.answer === null ? [] : [item.answer]).map(String),
    );
    const correct = new Set((item.correct_answers ?? []).map(String));
    const options = optionList(item.options);
    const structured = !Array.isArray(item.options);

    return (
        <Card>
            <CardContent className="grid gap-3 pt-6">
                <div className="flex items-start justify-between gap-3">
                    <p className="text-sm whitespace-pre-wrap">
                        <span className="mr-1 font-semibold">{index + 1}.</span>
                        {item.type === 'cloze' || item.type === 'drag_drop_text' ? 'Fill in the gaps.' : item.prompt}
                    </p>
                    {item.correct !== undefined && item.correct !== null ? (
                        <Badge variant={item.correct ? 'success' : 'destructive'} className="shrink-0">
                            {item.correct ? 'Correct' : 'Not fully correct'}
                        </Badge>
                    ) : null}
                    {item.earned !== undefined ? (
                        <Badge variant="outline" className="shrink-0 tabular-nums">
                            {item.earned ?? '—'} / {item.points}
                        </Badge>
                    ) : null}
                </div>
                {structured ? (
                    <>
                        <RichAnswerInput
                            question={{
                                id: item.id,
                                type: item.type,
                                prompt: item.prompt,
                                options: item.options,
                                points: item.points,
                            }}
                            answer={item.answer ?? undefined}
                            onChange={() => {}}
                            disabled
                        />
                        {answersVisible && item.correct_answers ? (
                            <p className="text-xs text-muted-foreground">Right answer: {rightAnswerText(item)}</p>
                        ) : null}
                    </>
                ) : options.length ? (
                    <ul className="grid gap-1">
                        {options.map((option, i) => {
                            const isChosen = chosen.has(String(i));
                            const isCorrect = answersVisible && correct.has(String(i));
                            return (
                                <li
                                    key={i}
                                    className={cn(
                                        'flex items-center gap-2 rounded-md border px-3 py-1.5 text-sm',
                                        isCorrect && 'border-emerald-400 bg-emerald-50 dark:bg-emerald-950',
                                        isChosen &&
                                            answersVisible &&
                                            !isCorrect &&
                                            'border-red-300 bg-red-50 dark:bg-red-950',
                                    )}
                                >
                                    {isCorrect ? (
                                        <Check className="h-4 w-4 text-emerald-600" aria-label="Correct answer" />
                                    ) : null}
                                    {isChosen && answersVisible && !isCorrect ? (
                                        <X className="h-4 w-4 text-red-600" aria-label="Incorrect" />
                                    ) : null}
                                    <span>{option}</span>
                                    {isChosen ? (
                                        <span className="ml-auto text-xs text-muted-foreground">Your answer</span>
                                    ) : null}
                                </li>
                            );
                        })}
                    </ul>
                ) : (
                    <div className="rounded-md bg-muted px-3 py-2 text-sm whitespace-pre-wrap">
                        {typeof item.answer === 'string' && item.answer ? (
                            item.answer
                        ) : (
                            <span className="text-muted-foreground">No answer</span>
                        )}
                    </div>
                )}
                {answersVisible && item.type === 'short_answer' && item.correct_answers?.length ? (
                    <p className="text-xs text-muted-foreground">Accepted: {item.correct_answers.join(' · ')}</p>
                ) : null}
                {answersVisible && item.explanation ? (
                    <p className="text-sm text-muted-foreground">{item.explanation}</p>
                ) : null}
            </CardContent>
        </Card>
    );
}

function rightAnswerText(item: ReviewItem) {
    const options = Array.isArray(item.options) ? {} : item.options;
    const key = item.correct_answers ?? [];
    const pick = (list: string[] | undefined, value: unknown) =>
        value === null || value === undefined ? '—' : (list?.[Number(value)] ?? '—');
    switch (item.type) {
        case 'matching':
            return (options.stems ?? []).map((stem, i) => `${stem} → ${pick(options.choices, key[i])}`).join(' · ');
        case 'drag_drop_text':
            return key.map((value) => pick(options.choices, value)).join(' · ');
        case 'ordering':
            return key.map((value) => pick(options.items, value)).join(' → ');
        case 'cloze':
            return key
                .map((value, i) => {
                    const part = options.parts?.[i];
                    return part?.type === 'multi_choice' ? pick(part.choices ?? [], value) : String(value ?? '—');
                })
                .join(' · ');
        case 'numerical':
            return key
                .map((value) => {
                    const answer = value as unknown as { value?: number; tolerance?: number } | null;
                    return answer ? `${answer.value}${answer.tolerance ? ` ± ${answer.tolerance}` : ''}` : '—';
                })
                .join(' or ');
        default:
            return key.map((value) => String(value ?? '—')).join(' · ');
    }
}
