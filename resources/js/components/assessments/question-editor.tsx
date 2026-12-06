import { useForm } from '@inertiajs/react';
import { Plus, Trash2 } from 'lucide-react';
import { useId, type FormEvent } from 'react';

import { Button } from '@/components/ui/button';
import { Field, Input, InputError, Select, Textarea } from '@/components/ui/form';

import { optionList, optionObject, questionTypeLabels, type AuthoredQuestion, type QuestionType } from './types';

interface QuestionData {
    type: QuestionType;
    prompt: string;
    options: string[];
    correct: number[];
    accepted_answers: string[];
    explanation: string;
    points: number;
    stems: string[];
    numeric_answer: string;
    tolerance: string;
    units: { unit: string; multiplier: string }[];
    min_words: string;
    max_words: string;
}

function initial(question?: AuthoredQuestion): QuestionData {
    const blank: QuestionData = {
        type: 'multiple_choice',
        prompt: '',
        options: ['', ''],
        correct: [0],
        accepted_answers: [''],
        explanation: '',
        points: 1,
        stems: ['', ''],
        numeric_answer: '',
        tolerance: '0',
        units: [],
        min_words: '',
        max_words: '',
    };
    if (!question) return blank;

    const object = optionObject(question.options);
    const key = question.correct_answers;
    const base = {
        ...blank,
        type: question.type,
        prompt: question.prompt,
        explanation: question.explanation ?? '',
        points: question.points,
    };
    switch (question.type) {
        case 'short_answer':
            return { ...base, correct: [], accepted_answers: key.map(String) };
        case 'matching':
            return {
                ...base,
                stems: object.stems ?? ['', ''],
                options: object.choices ?? ['', ''],
                correct: key.map(Number),
            };
        case 'ordering':
            return { ...base, options: object.items ?? ['', ''] };
        case 'drag_drop_text':
            return { ...base, options: object.choices ?? ['', ''] };
        case 'numerical': {
            const first = (key[0] ?? {}) as { value?: number; tolerance?: number };
            return {
                ...base,
                numeric_answer: first.value?.toString() ?? '',
                tolerance: first.tolerance?.toString() ?? '0',
                units: (object.units ?? []).map((unit) => ({ unit: unit.unit, multiplier: String(unit.multiplier) })),
            };
        }
        case 'long_answer':
            return {
                ...base,
                min_words: object.min_words?.toString() ?? '',
                max_words: object.max_words?.toString() ?? '',
            };
        case 'cloze':
            return base;
        default: {
            const list = optionList(question.options);
            return { ...base, options: list.length ? list : ['', ''], correct: key.map(Number) };
        }
    }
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
        form.transform((values) => ({
            ...values,
            numeric_answer: values.numeric_answer === '' ? null : Number(values.numeric_answer),
            tolerance: values.tolerance === '' ? null : Number(values.tolerance),
            units: values.units
                .filter((unit) => unit.unit.trim())
                .map((unit) => ({ unit: unit.unit, multiplier: Number(unit.multiplier || 1) })),
            min_words: values.min_words === '' ? null : Number(values.min_words),
            max_words: values.max_words === '' ? null : Number(values.max_words),
        }));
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
                        onChange={(e) => {
                            const type = e.target.value as QuestionType;
                            setData((current) => ({
                                ...current,
                                type,
                                correct: type === 'matching' ? current.stems.map((_, i) => i) : [0],
                            }));
                        }}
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
                <div className="grid gap-3">
                    <p className="rounded-md bg-muted px-3 py-2 text-sm text-muted-foreground">
                        Essay answers go to the grading queue, where you award points and leave feedback.
                    </p>
                    <div className="grid gap-4 sm:grid-cols-2">
                        <Field label="Minimum words" htmlFor={`${id}-min-words`} error={err.min_words}>
                            <Input
                                id={`${id}-min-words`}
                                type="number"
                                min={0}
                                value={data.min_words}
                                onChange={(e) => setData('min_words', e.target.value)}
                            />
                        </Field>
                        <Field label="Maximum words" htmlFor={`${id}-max-words`} error={err.max_words}>
                            <Input
                                id={`${id}-max-words`}
                                type="number"
                                min={0}
                                value={data.max_words}
                                onChange={(e) => setData('max_words', e.target.value)}
                            />
                        </Field>
                    </div>
                </div>
            ) : null}

            {data.type === 'matching' ? (
                <fieldset className="grid gap-2">
                    <legend className="mb-1 text-sm font-medium">
                        Pairs{' '}
                        <span className="font-normal text-muted-foreground">
                            — learners match each item to an answer
                        </span>
                    </legend>
                    {data.stems.map((stem, index) => (
                        <div key={index} className="grid gap-2 sm:grid-cols-[1fr_1fr_auto]">
                            <Input
                                aria-label={`Item ${index + 1}`}
                                value={stem}
                                onChange={(e) =>
                                    setData(
                                        'stems',
                                        data.stems.map((s, i) => (i === index ? e.target.value : s)),
                                    )
                                }
                            />
                            <Input
                                aria-label={`Match ${index + 1}`}
                                value={data.options[data.correct[index] ?? index] ?? ''}
                                onChange={(e) => {
                                    const options = [...data.options];
                                    while (options.length <= index) options.push('');
                                    options[index] = e.target.value;
                                    setData((current) => ({
                                        ...current,
                                        options,
                                        correct: current.stems.map((_, i) => i),
                                    }));
                                }}
                            />
                            <Button
                                variant="ghost"
                                size="icon"
                                aria-label={`Remove pair ${index + 1}`}
                                disabled={data.stems.length <= 2}
                                onClick={() =>
                                    setData((current) => ({
                                        ...current,
                                        stems: current.stems.filter((_, i) => i !== index),
                                        options: current.options.filter((_, i) => i !== index),
                                        correct: current.stems.filter((_, i) => i !== index).map((_, i) => i),
                                    }))
                                }
                            >
                                <Trash2 className="h-4 w-4" />
                            </Button>
                        </div>
                    ))}
                    <div>
                        <Button
                            variant="outline"
                            size="sm"
                            onClick={() =>
                                setData((current) => ({
                                    ...current,
                                    stems: [...current.stems, ''],
                                    options: [...current.options.slice(0, current.stems.length), ''],
                                    correct: [...current.stems, ''].map((_, i) => i),
                                }))
                            }
                        >
                            <Plus className="h-4 w-4" /> Add pair
                        </Button>
                    </div>
                    <InputError message={err.stems ?? err.options ?? err.correct} />
                </fieldset>
            ) : null}

            {data.type === 'ordering' || data.type === 'drag_drop_text' ? (
                <fieldset className="grid gap-2">
                    <legend className="mb-1 text-sm font-medium">
                        {data.type === 'ordering' ? 'Items in the correct order' : 'Words'}
                        {data.type === 'drag_drop_text' ? (
                            <span className="font-normal text-muted-foreground">
                                {' '}
                                — write [[1]], [[2]]… in the prompt where each word belongs
                            </span>
                        ) : null}
                    </legend>
                    {data.options.map((option, index) => (
                        <div key={index} className="flex items-center gap-2">
                            <span className="w-6 text-sm text-muted-foreground tabular-nums">{index + 1}.</span>
                            <Input
                                value={option}
                                aria-label={`${data.type === 'ordering' ? 'Item' : 'Word'} ${index + 1}`}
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
                                onClick={() =>
                                    setData(
                                        'options',
                                        data.options.filter((_, i) => i !== index),
                                    )
                                }
                                disabled={data.options.length <= 2}
                                aria-label={`Remove ${index + 1}`}
                            >
                                <Trash2 className="h-4 w-4" />
                            </Button>
                        </div>
                    ))}
                    <div>
                        <Button variant="outline" size="sm" onClick={() => setData('options', [...data.options, ''])}>
                            <Plus className="h-4 w-4" /> Add {data.type === 'ordering' ? 'item' : 'word'}
                        </Button>
                    </div>
                    <InputError message={err.options} />
                </fieldset>
            ) : null}

            {data.type === 'numerical' ? (
                <fieldset className="grid gap-3">
                    <legend className="mb-1 text-sm font-medium">Correct answer</legend>
                    <div className="grid gap-4 sm:grid-cols-2">
                        <Field label="Answer" htmlFor={`${id}-numeric`} error={err.numeric_answer}>
                            <Input
                                id={`${id}-numeric`}
                                inputMode="decimal"
                                value={data.numeric_answer}
                                onChange={(e) => setData('numeric_answer', e.target.value)}
                            />
                        </Field>
                        <Field label="Accept within ±" htmlFor={`${id}-tolerance`} error={err.tolerance}>
                            <Input
                                id={`${id}-tolerance`}
                                inputMode="decimal"
                                value={data.tolerance}
                                onChange={(e) => setData('tolerance', e.target.value)}
                            />
                        </Field>
                    </div>
                    <div className="grid gap-2">
                        <p className="text-sm font-medium">
                            Units{' '}
                            <span className="font-normal text-muted-foreground">— the first is the base unit</span>
                        </p>
                        {data.units.map((unit, index) => (
                            <div key={index} className="flex items-center gap-2">
                                <Input
                                    aria-label={`Unit ${index + 1}`}
                                    className="w-28"
                                    value={unit.unit}
                                    onChange={(e) =>
                                        setData(
                                            'units',
                                            data.units.map((u, i) =>
                                                i === index ? { ...u, unit: e.target.value } : u,
                                            ),
                                        )
                                    }
                                />
                                <span className="text-sm text-muted-foreground">×</span>
                                <Input
                                    aria-label={`Unit ${index + 1} multiplier`}
                                    className="w-28"
                                    inputMode="decimal"
                                    value={unit.multiplier}
                                    onChange={(e) =>
                                        setData(
                                            'units',
                                            data.units.map((u, i) =>
                                                i === index ? { ...u, multiplier: e.target.value } : u,
                                            ),
                                        )
                                    }
                                />
                                <Button
                                    variant="ghost"
                                    size="icon"
                                    aria-label={`Remove unit ${index + 1}`}
                                    onClick={() =>
                                        setData(
                                            'units',
                                            data.units.filter((_, i) => i !== index),
                                        )
                                    }
                                >
                                    <Trash2 className="h-4 w-4" />
                                </Button>
                            </div>
                        ))}
                        <div>
                            <Button
                                variant="outline"
                                size="sm"
                                onClick={() =>
                                    setData('units', [
                                        ...data.units,
                                        { unit: '', multiplier: data.units.length ? '' : '1' },
                                    ])
                                }
                            >
                                <Plus className="h-4 w-4" /> Add unit
                            </Button>
                        </div>
                        <InputError message={err.units} />
                    </div>
                </fieldset>
            ) : null}

            {data.type === 'cloze' ? (
                <p className="rounded-md bg-muted px-3 py-2 text-xs text-muted-foreground">
                    Embed answers in the prompt: <code>{'{1:SHORTANSWER:=Paris~%50%paris city}'}</code>,{' '}
                    <code>{'{1:MULTICHOICE:wrong~=right}'}</code>, <code>{'{2:NUMERICAL:=3.14:0.01}'}</code>. The first
                    number is the gap's weight.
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
