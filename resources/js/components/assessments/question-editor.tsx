import { useForm } from '@inertiajs/react';
import { Plus, Trash2 } from 'lucide-react';
import { useId, type FormEvent } from 'react';

import { Button } from '@/components/ui/button';
import { Field, Input, InputError, Select, Textarea } from '@/components/ui/form';

import { questionTypeLabels, type AuthoredQuestion, type QuestionType } from './types';

interface QuestionData {
    type: QuestionType;
    prompt: string;
    options: string[];
    correct: number[];
    accepted_answers: string[];
    explanation: string;
    points: number;
}

function initial(question?: AuthoredQuestion): QuestionData {
    if (!question) {
        return {
            type: 'multiple_choice',
            prompt: '',
            options: ['', ''],
            correct: [0],
            accepted_answers: [''],
            explanation: '',
            points: 1,
        };
    }
    const isText = question.type === 'short_answer';
    return {
        type: question.type,
        prompt: question.prompt,
        options: question.options.length ? question.options : ['', ''],
        correct: isText ? [] : question.correct_answers.map(Number),
        accepted_answers: isText ? question.correct_answers.map(String) : [''],
        explanation: question.explanation ?? '',
        points: question.points,
    };
}

/** Creates or edits a question. `action` is the POST (create) or PUT (update) URL. */
export function QuestionEditor({
    action,
    question,
    onDone,
}: {
    action: string;
    question?: AuthoredQuestion;
    onDone?: () => void;
}) {
    const id = useId();
    const form = useForm<QuestionData>(initial(question));
    const { data, setData, errors, processing } = form;
    const hasChoices = data.type === 'multiple_choice' || data.type === 'multiple_select';

    function submit(event: FormEvent) {
        event.preventDefault();
        const options = { preserveScroll: true, onSuccess: () => (question ? onDone?.() : form.reset()) };
        if (question) form.put(action, options);
        else form.post(action, options);
    }

    function toggleCorrect(index: number) {
        if (data.type === 'multiple_select') {
            setData(
                'correct',
                data.correct.includes(index) ? data.correct.filter((i) => i !== index) : [...data.correct, index],
            );
        } else {
            setData('correct', [index]);
        }
    }

    function removeOption(index: number) {
        setData((current) => ({
            ...current,
            options: current.options.filter((_, i) => i !== index),
            correct: current.correct.filter((i) => i !== index).map((i) => (i > index ? i - 1 : i)),
        }));
    }

    const err = errors as Record<string, string | undefined>;

    return (
        <form onSubmit={submit} className="grid gap-4" aria-label={question ? 'Edit question' : 'New question'}>
            <div className="grid gap-4 sm:grid-cols-[1fr_8rem]">
                <Field label="Question type" htmlFor={`${id}-type`} error={err.type}>
                    <Select
                        id={`${id}-type`}
                        value={data.type}
                        onChange={(e) =>
                            setData((current) => ({ ...current, type: e.target.value as QuestionType, correct: [0] }))
                        }
                    >
                        {Object.entries(questionTypeLabels).map(([value, label]) => (
                            <option key={value} value={value}>
                                {label}
                            </option>
                        ))}
                    </Select>
                </Field>
                <Field label="Points" htmlFor={`${id}-points`} error={err.points}>
                    <Input
                        id={`${id}-points`}
                        type="number"
                        min={0}
                        max={1000}
                        value={data.points}
                        onChange={(e) => setData('points', Number(e.target.value))}
                    />
                </Field>
            </div>

            <Field label="Prompt" htmlFor={`${id}-prompt`} error={err.prompt}>
                <Textarea
                    id={`${id}-prompt`}
                    value={data.prompt}
                    onChange={(e) => setData('prompt', e.target.value)}
                    required
                />
            </Field>

            {hasChoices ? (
                <fieldset className="grid gap-2">
                    <legend className="mb-1 text-sm font-medium">
                        Options{' '}
                        <span className="font-normal text-muted-foreground">
                            — mark the correct {data.type === 'multiple_select' ? 'ones' : 'one'}
                        </span>
                    </legend>
                    {data.options.map((option, index) => (
                        <div key={index} className="flex items-center gap-2">
                            <input
                                type={data.type === 'multiple_select' ? 'checkbox' : 'radio'}
                                name={`${id}-correct`}
                                checked={data.correct.includes(index)}
                                onChange={() => toggleCorrect(index)}
                                aria-label={`Option ${index + 1} is correct`}
                                className="h-4 w-4 accent-[var(--primary)]"
                            />
                            <Input
                                value={option}
                                aria-label={`Option ${index + 1}`}
                                onChange={(e) =>
                                    setData(
                                        'options',
                                        data.options.map((o, i) => (i === index ? e.target.value : o)),
                                    )
                                }
                            />
                            <Button
                                variant="ghost"
                                size="icon"
                                onClick={() => removeOption(index)}
                                disabled={data.options.length <= 2}
                                aria-label={`Remove option ${index + 1}`}
                            >
                                <Trash2 className="h-4 w-4" />
                            </Button>
                        </div>
                    ))}
                    <div>
                        <Button
                            variant="outline"
                            size="sm"
                            onClick={() => setData('options', [...data.options, ''])}
                            disabled={data.options.length >= 20}
                        >
                            <Plus className="h-4 w-4" /> Add option
                        </Button>
                    </div>
                    <InputError message={err.options ?? err.correct} />
                </fieldset>
            ) : null}

            {data.type === 'true_false' ? (
                <fieldset className="grid gap-2">
                    <legend className="mb-1 text-sm font-medium">Correct answer</legend>
                    {['True', 'False'].map((label, index) => (
                        <label key={label} className="inline-flex items-center gap-2 text-sm">
                            <input
                                type="radio"
                                name={`${id}-tf`}
                                checked={data.correct[0] === index}
                                onChange={() => setData('correct', [index])}
                                className="h-4 w-4 accent-[var(--primary)]"
                            />
                            {label}
                        </label>
                    ))}
                    <InputError message={err.correct} />
                </fieldset>
            ) : null}

            {data.type === 'short_answer' ? (
                <fieldset className="grid gap-2">
                    <legend className="mb-1 text-sm font-medium">
                        Accepted answers{' '}
                        <span className="font-normal text-muted-foreground">
                            — matched ignoring case and extra spaces
                        </span>
                    </legend>
                    {data.accepted_answers.map((answer, index) => (
                        <div key={index} className="flex items-center gap-2">
                            <Input
                                value={answer}
                                aria-label={`Accepted answer ${index + 1}`}
                                onChange={(e) =>
                                    setData(
                                        'accepted_answers',
                                        data.accepted_answers.map((a, i) => (i === index ? e.target.value : a)),
                                    )
                                }
                            />
                            <Button
                                variant="ghost"
                                size="icon"
                                onClick={() =>
                                    setData(
                                        'accepted_answers',
                                        data.accepted_answers.filter((_, i) => i !== index),
                                    )
                                }
                                disabled={data.accepted_answers.length <= 1}
                                aria-label={`Remove accepted answer ${index + 1}`}
                            >
                                <Trash2 className="h-4 w-4" />
                            </Button>
                        </div>
                    ))}
                    <div>
                        <Button
                            variant="outline"
                            size="sm"
                            onClick={() => setData('accepted_answers', [...data.accepted_answers, ''])}
                        >
                            <Plus className="h-4 w-4" /> Add accepted answer
                        </Button>
                    </div>
                    <InputError message={err.accepted_answers} />
                </fieldset>
            ) : null}

            {data.type === 'long_answer' ? (
                <p className="rounded-md bg-muted px-3 py-2 text-sm text-muted-foreground">
                    Essay answers go to the grading queue, where you award points and leave feedback.
                </p>
            ) : null}

            <Field label="Explanation (shown with feedback)" htmlFor={`${id}-explanation`} error={err.explanation}>
                <Textarea
                    id={`${id}-explanation`}
                    value={data.explanation}
                    onChange={(e) => setData('explanation', e.target.value)}
                    className="min-h-16"
                />
            </Field>

            <div className="flex gap-2">
                <Button type="submit" disabled={processing}>
                    {processing ? 'Saving…' : question ? 'Save question' : 'Add question'}
                </Button>
                {question && onDone ? (
                    <Button variant="ghost" onClick={onDone}>
                        Cancel
                    </Button>
                ) : null}
            </div>
        </form>
    );
}
