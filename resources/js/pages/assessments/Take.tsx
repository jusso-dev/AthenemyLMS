import { router, useForm, useHttp } from '@inertiajs/react';
import { Clock, Save } from 'lucide-react';
import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react';

import {
    learnUrl,
    type Answer,
    type Answers,
    type AssessmentType,
    type CourseRef,
    type LearnerQuestion,
} from '@/components/assessments/types';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, InputError, Textarea } from '@/components/ui/form';
import { PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { cn } from '@/lib/utils';

import { PreviewNotice } from './Intro';

interface Props {
    course: CourseRef;
    assessment: { id: number; title: string; description: string | null; type: AssessmentType };
    attempt: {
        id: number;
        attempt_number: number;
        started_at: string;
        deadline_at: string | null;
        answers: Answers;
        is_preview: boolean;
    };
    server_now: string;
    questions: LearnerQuestion[];
}

/** Submit this long before the deadline so ordinary latency still lands in time. */
const SUBMIT_EARLY_MS = 2000;

export default function Take({ course, assessment, attempt, server_now, questions }: Props) {
    const attemptUrl = learnUrl(course, assessment.id, `/attempts/${attempt.id}`);
    const form = useForm<{ answers: Answers; response_text: string; file: File | null }>({
        answers: attempt.answers ?? {},
        response_text: '',
        file: null,
    });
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
                {questions.map((question, index) => (
                    <QuestionCard
                        key={question.id}
                        question={question}
                        index={index}
                        answer={form.data.answers[question.id]}
                        onChange={(answer) => setAnswer(question.id, answer)}
                    />
                ))}

                {isAssignment ? (
                    <Card>
                        <CardHeader>
                            <CardTitle>Your submission</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-4">
                            <Field label="Response" htmlFor="response_text" error={form.errors.response_text}>
                                <Textarea
                                    id="response_text"
                                    value={form.data.response_text}
                                    onChange={(e) => form.setData('response_text', e.target.value)}
                                    className="min-h-40"
                                />
                            </Field>
                            <Field
                                label="File (PDF, Word, image, or zip up to 15 MB)"
                                htmlFor="file"
                                error={form.errors.file}
                            >
                                <input
                                    id="file"
                                    type="file"
                                    onChange={(e) => form.setData('file', e.target.files?.[0] ?? null)}
                                    className="text-sm file:mr-3 file:rounded-md file:border file:border-input file:bg-card file:px-3 file:py-1.5 file:text-sm"
                                />
                            </Field>
                        </CardContent>
                    </Card>
                ) : null}

                <InputError message={(form.errors as Record<string, string>).answers} />
                <div className="flex items-center gap-3">
                    <Button
                        type="submit"
                        variant="gold"
                        disabled={form.processing}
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
    const selected = Array.isArray(answer) ? answer : [];

    return (
        <Card>
            <CardContent className="pt-6">
                <fieldset className="grid gap-3">
                    <legend className="mb-2 flex w-full items-start justify-between gap-3">
                        <span className="text-sm whitespace-pre-wrap">
                            <span className="mr-1 font-semibold">{index + 1}.</span>
                            {question.prompt}
                        </span>
                        <Badge variant="outline" className="shrink-0">
                            {question.points} {question.points === 1 ? 'pt' : 'pts'}
                        </Badge>
                    </legend>

                    {question.type === 'multiple_choice' || question.type === 'true_false'
                        ? question.options.map((option, i) => (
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
                            {question.options.map((option, i) => (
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

                    {question.type === 'long_answer' ? (
                        <Textarea
                            aria-label="Your answer"
                            className="min-h-40"
                            value={typeof answer === 'string' ? answer : ''}
                            onChange={(e) => onChange(e.target.value)}
                        />
                    ) : null}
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
                urgent ? 'bg-destructive text-destructive-foreground' : 'bg-navy text-white',
            )}
        >
            <Clock className="h-4 w-4" aria-hidden="true" />
            {label}
            {urgent ? <span className="sr-only"> — less than a minute left</span> : null}
        </div>
    );
}
