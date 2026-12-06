import { router, useForm, useHttp } from '@inertiajs/react';
import { ChevronLeft, ChevronRight, Clock, Save } from 'lucide-react';
import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react';

import { RichAnswerInput, WordCount, countWords } from '@/components/assessments/answer-inputs';
import {
    learnUrl,
    optionList,
    type Answer,
    type Answers,
    type AssessmentType,
    type CourseRef,
    type LearnerQuestion,
} from '@/components/assessments/types';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, InputError, Textarea } from '@/components/ui/form';
import { PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { cn } from '@/lib/utils';

import { PreviewNotice } from './Intro';

interface Props {
    course: CourseRef;
    assessment: {
        id: number;
        title: string;
        description: string | null;
        type: AssessmentType;
        questions_per_page: number;
        submission_statement: string | null;
        word_limit: number | null;
        accepted_file_types: string[];
        max_files: number;
        drafts_enabled: boolean;
        due_at: string | null;
        team_submission: boolean;
    };
    attempt: {
        id: number;
        attempt_number: number;
        started_at: string;
        deadline_at: string | null;
        answers: Answers;
        is_preview: boolean;
        draft_text: string | null;
    };
    draft_files: { id: number; name: string; size: number }[];
    server_now: string;
    questions: LearnerQuestion[];
}

/** Submit this long before the deadline so ordinary latency still lands in time. */
const SUBMIT_EARLY_MS = 2000;

export default function Take({ course, assessment, attempt, draft_files, server_now, questions }: Props) {
    const attemptUrl = learnUrl(course, assessment.id, `/attempts/${attempt.id}`);
    const form = useForm<{ answers: Answers; response_text: string; files: File[]; statement_accepted: boolean }>({
        answers: attempt.answers ?? {},
        response_text: attempt.draft_text ?? '',
        files: [],
        statement_accepted: false,
    });
    const perPage = assessment.questions_per_page > 0 ? assessment.questions_per_page : questions.length || 1;
    const pages = Math.max(1, Math.ceil(questions.length / perPage));
    const [page, setPage] = useState(0);
    const shown = questions.slice(page * perPage, page * perPage + perPage);
    const autosave = useHttp<{ answers: Answers }>('put', attemptUrl, { answers: attempt.answers ?? {} });
    const [savedAt, setSavedAt] = useState<Date | null>(null);
    const submitted = useRef(false);
    const isAssignment = assessment.type === 'assignment';

    const submit = useCallback(() => {
        if (submitted.current) return;
        submitted.current = true;
        form.post(`${attemptUrl}/submission`, {
            forceFormData: isAssignment,
            onError: () => {
                submitted.current = false;
            },
        });
    }, [attemptUrl, form, isAssignment]);

    // Autosave a moment after the learner stops changing answers. A rejected save means the
    // attempt was closed server-side, so reload to land on the result...
    const latest = useRef(form.data.answers);
    latest.current = form.data.answers;
    const answersJson = JSON.stringify(form.data.answers);
    useEffect(() => {
        if (answersJson === JSON.stringify(attempt.answers ?? {})) return;
        const timer = window.setTimeout(() => {
            if (submitted.current) return;
            autosave.transform(() => ({ answers: latest.current }));
            autosave
                .put(attemptUrl)
                .then(() => setSavedAt(new Date()))
                .catch(() => !submitted.current && router.reload());
        }, 800);
        return () => window.clearTimeout(timer);
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [answersJson]);

    function setAnswer(questionId: number, answer: Answer) {
        form.setData('answers', { ...form.data.answers, [questionId]: answer });
    }

    function onSubmit(event: FormEvent) {
        event.preventDefault();
        submit();
    }

    function saveDraft() {
        form.transform((data) => ({ response_text: data.response_text, files: data.files }));
        form.post(`${attemptUrl}/draft`, {
            forceFormData: true,
            preserveScroll: true,
            onSuccess: () => form.setData('files', []),
            onFinish: () => form.transform((data) => data),
        });
    }

    const words = countWords(form.data.response_text);
    const accept = assessment.accepted_file_types.length
        ? assessment.accepted_file_types.map((ext) => `.${ext}`).join(',')
        : undefined;
    const statementRequired = Boolean(assessment.submission_statement?.trim());

    const answered = questions.filter((q) => {
        const a = form.data.answers[q.id];
        return a !== undefined && a !== '' && !(Array.isArray(a) && a.length === 0);
    }).length;

    return (
        <AppLayout title={assessment.title}>
            <PageHeader
                eyebrow={`${course.title} · ${attempt.is_preview ? 'Preview' : `Attempt ${attempt.attempt_number}`}`}
                title={assessment.title}
                description={assessment.description ?? undefined}
            />
            {attempt.is_preview ? <PreviewNotice /> : null}

            <div className="sticky top-0 z-10 -mx-4 mb-6 flex flex-wrap items-center justify-between gap-3 border-b bg-background/95 px-4 py-3 backdrop-blur">
                <div className="text-sm text-muted-foreground">
                    {questions.length ? `${answered} of ${questions.length} answered` : 'Hand in your work below.'}
                    {savedAt ? (
                        <span className="ml-3 inline-flex items-center gap-1">
                            <Save className="h-3.5 w-3.5" aria-hidden="true" /> Saved {savedAt.toLocaleTimeString()}
                        </span>
                    ) : null}
                </div>
                {attempt.deadline_at ? (
                    <Countdown deadline={attempt.deadline_at} serverNow={server_now} onExpire={submit} />
                ) : null}
            </div>

            <form
                onSubmit={onSubmit}
                className="grid max-w-3xl gap-4"
                encType={isAssignment ? 'multipart/form-data' : undefined}
            >
                {shown.map((question, index) => (
                    <QuestionCard
                        key={question.id}
                        question={question}
                        index={page * perPage + index}
                        answer={form.data.answers[question.id]}
                        onChange={(answer) => setAnswer(question.id, answer)}
                    />
                ))}

                {pages > 1 ? (
                    <nav aria-label="Quiz pages" className="flex flex-wrap items-center gap-2">
                        <Button variant="outline" disabled={page === 0} onClick={() => setPage(page - 1)}>
                            <ChevronLeft className="h-4 w-4" /> Previous page
                        </Button>
                        {Array.from({ length: pages }, (_, i) => (
                            <Button
                                key={i}
                                variant={i === page ? 'default' : 'ghost'}
                                size="sm"
                                aria-current={i === page ? 'page' : undefined}
                                aria-label={`Page ${i + 1}`}
                                onClick={() => setPage(i)}
                            >
                                {i + 1}
                            </Button>
                        ))}
                        <Button variant="outline" disabled={page === pages - 1} onClick={() => setPage(page + 1)}>
                            Next page <ChevronRight className="h-4 w-4" />
                        </Button>
                    </nav>
                ) : null}

                {isAssignment ? (
                    <Card>
                        <CardHeader>
                            <CardTitle>Your submission</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-4">
                            {assessment.due_at ? (
                                <p className="text-sm text-muted-foreground">
                                    Due {new Date(assessment.due_at).toLocaleString()}
                                    {assessment.team_submission ? ' · your team hands in once for everyone' : ''}
                                </p>
                            ) : assessment.team_submission ? (
                                <p className="text-sm text-muted-foreground">Your team hands in once for everyone.</p>
                            ) : null}
                            <Field label="Response" htmlFor="response_text" error={form.errors.response_text}>
                                <Textarea
                                    id="response_text"
                                    value={form.data.response_text}
                                    onChange={(e) => form.setData('response_text', e.target.value)}
                                    className="min-h-40"
                                />
                            </Field>
                            <WordCount
                                words={words}
                                max={assessment.word_limit}
                                warn={assessment.word_limit !== null && words > assessment.word_limit}
                            />
                            {draft_files.length ? (
                                <div className="text-sm">
                                    <p className="font-medium">Files in your draft</p>
                                    <ul className="list-inside list-disc text-muted-foreground">
                                        {draft_files.map((file) => (
                                            <li key={file.id}>{file.name}</li>
                                        ))}
                                    </ul>
                                </div>
                            ) : null}
                            <Field
                                label={`Files (up to ${assessment.max_files}${assessment.accepted_file_types.length ? `; ${assessment.accepted_file_types.join(', ')}` : ''}, 15 MB each)`}
                                htmlFor="files"
                                error={(form.errors as Record<string, string | undefined>).files}
                            >
                                <input
                                    id="files"
                                    type="file"
                                    multiple={assessment.max_files > 1}
                                    accept={accept}
                                    onChange={(e) => form.setData('files', Array.from(e.target.files ?? []))}
                                    className="text-sm file:mr-3 file:rounded-md file:border file:border-input file:bg-card file:px-3 file:py-1.5 file:text-sm"
                                />
                            </Field>
                            {statementRequired ? (
                                <div className="rounded-md border bg-muted/40 p-3 text-sm">
                                    <Checkbox
                                        label={assessment.submission_statement}
                                        checked={form.data.statement_accepted}
                                        onChange={(e) => form.setData('statement_accepted', e.target.checked)}
                                    />
                                    <InputError
                                        message={(form.errors as Record<string, string | undefined>).statement_accepted}
                                    />
                                </div>
                            ) : null}
                            {assessment.drafts_enabled && !attempt.is_preview ? (
                                <div>
                                    <Button variant="outline" disabled={form.processing} onClick={saveDraft}>
                                        Save draft
                                    </Button>
                                    <span className="ml-3 text-xs text-muted-foreground">
                                        Drafts aren't visible to markers until you submit.
                                    </span>
                                </div>
                            ) : null}
                        </CardContent>
                    </Card>
                ) : null}

                <InputError message={(form.errors as Record<string, string>).answers} />
                <div className="flex items-center gap-3">
                    <Button
                        type="submit"
                        variant="gold"
                        disabled={form.processing || (statementRequired && !form.data.statement_accepted)}
                        onClick={(e) => {
                            if (
                                questions.length &&
                                answered < questions.length &&
                                !window.confirm('Some questions are unanswered. Submit anyway?')
                            ) {
                                e.preventDefault();
                            }
                        }}
                    >
                        {form.processing ? 'Submitting…' : 'Submit'}
                    </Button>
                    <span className="text-xs text-muted-foreground">You can't change answers after submitting.</span>
                </div>
            </form>
        </AppLayout>
    );
}

function QuestionCard({
    question,
    index,
    answer,
    onChange,
}: {
    question: LearnerQuestion;
    index: number;
    answer: Answer | undefined;
    onChange: (answer: Answer) => void;
}) {
    const name = `q-${question.id}`;
    const selected = Array.isArray(answer) ? (answer.filter((x) => typeof x === 'number') as number[]) : [];
    const choices = optionList(question.options);
    const gapped = question.type === 'cloze' || question.type === 'drag_drop_text';

    return (
        <Card>
            <CardContent className="pt-6">
                <fieldset className="grid gap-3">
                    <legend className="mb-2 flex w-full items-start justify-between gap-3">
                        <span className="text-sm whitespace-pre-wrap">
                            <span className="mr-1 font-semibold">{index + 1}.</span>
                            {gapped
                                ? question.type === 'cloze'
                                    ? 'Fill in the gaps.'
                                    : 'Drag or choose a word for each gap.'
                                : question.prompt}
                        </span>
                        <Badge variant="outline" className="shrink-0">
                            {question.points} {question.points === 1 ? 'pt' : 'pts'}
                        </Badge>
                    </legend>

                    {question.type === 'multiple_choice' || question.type === 'true_false'
                        ? choices.map((option, i) => (
                              <Choice
                                  key={i}
                                  type="radio"
                                  name={name}
                                  checked={answer === i}
                                  onChange={() => onChange(i)}
                                  label={option}
                              />
                          ))
                        : null}

                    {question.type === 'multiple_select' ? (
                        <>
                            <p className="text-xs text-muted-foreground">Select all that apply.</p>
                            {choices.map((option, i) => (
                                <Choice
                                    key={i}
                                    type="checkbox"
                                    name={name}
                                    checked={selected.includes(i)}
                                    onChange={() =>
                                        onChange(
                                            selected.includes(i) ? selected.filter((x) => x !== i) : [...selected, i],
                                        )
                                    }
                                    label={option}
                                />
                            ))}
                        </>
                    ) : null}

                    {question.type === 'short_answer' ? (
                        <input
                            aria-label="Your answer"
                            className="h-10 w-full rounded-md border border-input bg-card px-3 text-sm focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
                            value={typeof answer === 'string' ? answer : ''}
                            onChange={(e) => onChange(e.target.value)}
                        />
                    ) : null}

                    <RichAnswerInput question={question} answer={answer} onChange={onChange} />
                </fieldset>
            </CardContent>
        </Card>
    );
}

function Choice({
    type,
    name,
    checked,
    onChange,
    label,
}: {
    type: 'radio' | 'checkbox';
    name: string;
    checked: boolean;
    onChange: () => void;
    label: string;
}) {
    return (
        <label
            className={cn(
                'flex cursor-pointer items-center gap-3 rounded-md border px-3 py-2 text-sm transition-colors has-[:focus-visible]:ring-2 has-[:focus-visible]:ring-ring',
                checked ? 'border-gold bg-accent' : 'hover:bg-muted',
            )}
        >
            <input
                type={type}
                name={name}
                checked={checked}
                onChange={onChange}
                className="h-4 w-4 accent-[var(--primary)]"
            />
            {label}
        </label>
    );
}

/** Counts down against the server's clock, so a skewed device clock can't add time. */
function Countdown({ deadline, serverNow, onExpire }: { deadline: string; serverNow: string; onExpire: () => void }) {
    const [offset] = useState(() => new Date(serverNow).getTime() - Date.now());
    const [remaining, setRemaining] = useState(() => new Date(deadline).getTime() - (Date.now() + offset));
    const expired = useRef(false);

    useEffect(() => {
        const tick = () => {
            const left = new Date(deadline).getTime() - (Date.now() + offset);
            setRemaining(left);
            if (left <= SUBMIT_EARLY_MS && !expired.current) {
                expired.current = true;
                onExpire();
            }
        };
        tick();
        const timer = window.setInterval(tick, 1000);
        return () => window.clearInterval(timer);
    }, [deadline, offset, onExpire]);

    const seconds = Math.max(0, Math.floor(remaining / 1000));
    const label = `${Math.floor(seconds / 3600) ? `${Math.floor(seconds / 3600)}:` : ''}${String(Math.floor((seconds % 3600) / 60)).padStart(2, '0')}:${String(seconds % 60).padStart(2, '0')}`;
    const urgent = seconds <= 60;

    return (
        <div
            role="timer"
            aria-live={urgent ? 'assertive' : 'off'}
            aria-label={`Time remaining ${label}`}
            className={cn(
                'inline-flex items-center gap-2 rounded-md px-3 py-1.5 font-mono text-sm tabular-nums',
                urgent ? 'bg-destructive text-destructive-foreground' : 'bg-navy text-navy-foreground',
            )}
        >
            <Clock className="h-4 w-4" aria-hidden="true" />
            {label}
            {urgent ? <span className="sr-only"> — less than a minute left</span> : null}
        </div>
    );
}
