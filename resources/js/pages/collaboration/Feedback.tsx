import { Form } from '@inertiajs/react';
import { Download } from 'lucide-react';
import { useState } from 'react';

import {
    ActivityShell,
    BarChart,
    type ActivityRef,
    type CourseRef,
    type Frame,
} from '@/components/collaboration/shell';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, InputError, Textarea } from '@/components/ui/form';
import { useT } from '@/i18n';

interface Question {
    id: number;
    kind: string;
    label: string;
    html: string | null;
    options: string[];
    scale: number;
    required: boolean;
}

interface Result {
    id: number;
    kind: string;
    label: string;
    answered: number;
    bars: { label: string; count: number }[];
    average: number | null;
    min: number | null;
    max: number | null;
    texts: string[];
}

interface Props {
    course: CourseRef;
    activity: ActivityRef;
    settings: { anonymous: boolean; multiple_submissions: boolean };
    questions: Question[];
    submitted: number;
    open: boolean;
    can_respond: boolean;
    results: { count: number; questions: Result[] } | null;
    export_url: string | null;
    frame: Frame;
}

type Answer = string | string[];

export default function Feedback(props: Props) {
    const t = useT();
    const { course, activity, settings, questions, submitted, open, can_respond, results, export_url, frame } = props;
    const [answers, setAnswers] = useState<Record<string, Answer>>({});
    const set = (id: number, value: Answer) => setAnswers((current) => ({ ...current, [id]: value }));
    const toggle = (id: number, option: string, checked: boolean) => {
        const current = (answers[id] as string[] | undefined) ?? [];
        set(id, checked ? [...current, option] : current.filter((item) => item !== option));
    };

    return (
        <ActivityShell
            course={course}
            activity={activity}
            frame={frame}
            actions={
                export_url ? (
                    <div className="flex gap-2">
                        <a
                            href={`${export_url}?format=csv`}
                            className="inline-flex h-8 items-center gap-1 rounded-md border px-3 text-xs hover:bg-muted"
                        >
                            <Download className="h-3 w-3" aria-hidden="true" /> CSV
                        </a>
                        <a
                            href={`${export_url}?format=xlsx`}
                            className="inline-flex h-8 items-center gap-1 rounded-md border px-3 text-xs hover:bg-muted"
                        >
                            <Download className="h-3 w-3" aria-hidden="true" /> XLSX
                        </a>
                    </div>
                ) : null
            }
        >
            <div className="grid gap-6">
                {can_respond ? (
                    <Card>
                        <CardHeader>
                            <CardTitle className="text-base">{t('collaboration.feedback.respond')}</CardTitle>
                            <p className="text-xs text-muted-foreground">
                                {settings.anonymous
                                    ? t('collaboration.feedback.anonymous')
                                    : t('collaboration.feedback.named')}
                            </p>
                        </CardHeader>
                        <CardContent>
                            <Form
                                action={`${activity.learner_url}/responses`}
                                method="post"
                                transform={() => ({ answers: JSON.stringify(answers) })}
                                className="grid gap-5"
                                onSuccess={() => setAnswers({})}
                            >
                                {({ errors, processing }) => (
                                    <>
                                        {questions.map((question) => {
                                            const id = `q-${question.id}`;
                                            const error = (errors as Record<string, string>)[`answers.${question.id}`];
                                            const label = (
                                                <>
                                                    {question.label}
                                                    {question.required ? (
                                                        <span aria-hidden="true" className="text-destructive">
                                                            {' '}
                                                            *
                                                        </span>
                                                    ) : null}
                                                </>
                                            );
                                            if (question.kind === 'info') {
                                                return (
                                                    <div
                                                        key={question.id}
                                                        className="prose-lesson max-w-none rounded-md bg-muted/40 p-3 text-sm"
                                                        dangerouslySetInnerHTML={{ __html: question.html ?? '' }}
                                                    />
                                                );
                                            }
                                            if (
                                                question.kind === 'multiple_choice' ||
                                                question.kind === 'multiple_answer' ||
                                                question.kind === 'rating'
                                            ) {
                                                const choices =
                                                    question.kind === 'rating'
                                                        ? Array.from({ length: question.scale }, (_, index) =>
                                                              String(index + 1),
                                                          )
                                                        : question.options;
                                                const multiple = question.kind === 'multiple_answer';
                                                return (
                                                    <fieldset
                                                        key={question.id}
                                                        className="grid gap-2"
                                                        role={multiple ? 'group' : 'radiogroup'}
                                                        aria-required={multiple ? undefined : question.required}
                                                    >
                                                        <legend className="mb-1 text-sm font-medium">{label}</legend>
                                                        <div
                                                            className={
                                                                question.kind === 'rating'
                                                                    ? 'flex flex-wrap gap-2'
                                                                    : 'grid gap-1'
                                                            }
                                                        >
                                                            {choices.map((choice) => (
                                                                <label
                                                                    key={choice}
                                                                    className="flex items-center gap-2 text-sm"
                                                                >
                                                                    <input
                                                                        type={multiple ? 'checkbox' : 'radio'}
                                                                        name={id}
                                                                        value={choice}
                                                                        checked={
                                                                            multiple
                                                                                ? (
                                                                                      (answers[question.id] as
                                                                                          | string[]
                                                                                          | undefined) ?? []
                                                                                  ).includes(choice)
                                                                                : answers[question.id] === choice
                                                                        }
                                                                        onChange={(event) =>
                                                                            multiple
                                                                                ? toggle(
                                                                                      question.id,
                                                                                      choice,
                                                                                      event.target.checked,
                                                                                  )
                                                                                : set(question.id, choice)
                                                                        }
                                                                    />
                                                                    {choice}
                                                                </label>
                                                            ))}
                                                        </div>
                                                        <InputError message={error} />
                                                    </fieldset>
                                                );
                                            }
                                            return (
                                                <Field key={question.id} label={label} htmlFor={id} error={error}>
                                                    {question.kind === 'long_text' ? (
                                                        <Textarea
                                                            id={id}
                                                            rows={4}
                                                            value={(answers[question.id] as string | undefined) ?? ''}
                                                            onChange={(event) => set(question.id, event.target.value)}
                                                            aria-required={question.required}
                                                        />
                                                    ) : (
                                                        <Input
                                                            id={id}
                                                            type={question.kind === 'numeric' ? 'number' : 'text'}
                                                            step="any"
                                                            value={(answers[question.id] as string | undefined) ?? ''}
                                                            onChange={(event) => set(question.id, event.target.value)}
                                                            aria-required={question.required}
                                                        />
                                                    )}
                                                </Field>
                                            );
                                        })}
                                        <InputError message={errors.answers} />
                                        <div>
                                            <Button type="submit" disabled={processing}>
                                                {t('collaboration.feedback.submit')}
                                            </Button>
                                        </div>
                                    </>
                                )}
                            </Form>
                        </CardContent>
                    </Card>
                ) : (
                    <p className="rounded-md border bg-card p-4 text-sm">
                        {submitted > 0
                            ? t('collaboration.feedback.thanks')
                            : !open
                              ? t('collaboration.feedback.closed')
                              : t('collaboration.feedback.staff_preview')}
                    </p>
                )}

                {results ? (
                    <section aria-labelledby="feedback-results" className="grid gap-4">
                        <h2 id="feedback-results" className="font-serif text-lg font-semibold">
                            {t('collaboration.feedback.results', { count: results.count })}
                        </h2>
                        {results.questions.map((result) => (
                            <Card key={result.id}>
                                <CardHeader>
                                    <CardTitle className="text-base">{result.label}</CardTitle>
                                    <p className="text-xs text-muted-foreground">
                                        {t('collaboration.feedback.answered', { count: result.answered })}
                                        {result.average !== null
                                            ? ` · ${t('collaboration.feedback.average', { value: result.average })}`
                                            : ''}
                                        {result.min !== null && result.max !== null
                                            ? ` · ${t('collaboration.feedback.range', { min: result.min, max: result.max })}`
                                            : ''}
                                    </p>
                                </CardHeader>
                                <CardContent>
                                    {result.bars.length > 0 ? (
                                        <BarChart title={result.label} bars={result.bars} />
                                    ) : result.texts.length > 0 ? (
                                        <ul className="grid max-h-64 gap-2 overflow-y-auto text-sm">
                                            {result.texts.map((text, index) => (
                                                <li key={index} className="rounded-md border p-2 whitespace-pre-line">
                                                    {text}
                                                </li>
                                            ))}
                                        </ul>
                                    ) : (
                                        <p className="text-sm text-muted-foreground">
                                            {t('collaboration.feedback.no_answers')}
                                        </p>
                                    )}
                                </CardContent>
                            </Card>
                        ))}
                    </section>
                ) : null}
            </div>
        </ActivityShell>
    );
}
