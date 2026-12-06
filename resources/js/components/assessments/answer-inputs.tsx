import { ArrowDown, ArrowUp } from 'lucide-react';
import { Fragment, useState, type ReactNode } from 'react';

import { Select, Textarea } from '@/components/ui/form';
import { cn } from '@/lib/utils';

import { optionObject, type Answer, type LearnerQuestion } from './types';

type Slots = Array<number | null>;

function slots(answer: Answer | undefined, length: number): Slots {
    const list = Array.isArray(answer) ? answer : [];
    return Array.from({ length }, (_, i) => {
        const value = list[i];
        return typeof value === 'number' ? value : null;
    });
}

/** Inputs for the richer question types. Answers are positions in the learner's shown order. */
export function RichAnswerInput({
    question,
    answer,
    onChange,
    disabled = false,
}: {
    question: LearnerQuestion;
    answer: Answer | undefined;
    onChange: (answer: Answer) => void;
    disabled?: boolean;
}) {
    const options = optionObject(question.options);

    if (question.type === 'matching') {
        const stems = options.stems ?? [];
        const choices = options.choices ?? [];
        const current = slots(answer, stems.length);
        return (
            <div className="grid gap-2">
                {stems.map((stem, i) => (
                    <label key={i} className="grid items-center gap-2 text-sm sm:grid-cols-[1fr_16rem]">
                        <span>{stem}</span>
                        <Select
                            aria-label={`Match for ${stem}`}
                            value={current[i] ?? ''}
                            disabled={disabled}
                            onChange={(e) => {
                                const next = [...current];
                                next[i] = e.target.value === '' ? null : Number(e.target.value);
                                onChange(next);
                            }}
                        >
                            <option value="">Choose…</option>
                            {choices.map((choice, c) => (
                                <option key={c} value={c}>
                                    {choice}
                                </option>
                            ))}
                        </Select>
                    </label>
                ))}
            </div>
        );
    }

    if (question.type === 'ordering') {
        const items = options.items ?? [];
        const list =
            Array.isArray(answer) && answer.length === items.length ? (answer as number[]) : items.map((_, i) => i);
        const move = (from: number, to: number) => {
            if (to < 0 || to >= list.length) return;
            const next = [...list];
            [next[from], next[to]] = [next[to], next[from]];
            onChange(next);
        };
        return (
            <ol className="grid gap-2" aria-label="Put these in order">
                {list.map((itemIndex, position) => (
                    <li key={itemIndex} className="flex items-center gap-2 rounded-md border bg-card px-3 py-2 text-sm">
                        <span className="w-6 text-muted-foreground tabular-nums">{position + 1}.</span>
                        <span className="flex-1">{items[itemIndex]}</span>
                        <button
                            type="button"
                            className="rounded p-1 hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none disabled:opacity-40"
                            aria-label={`Move ${items[itemIndex]} up`}
                            disabled={disabled || position === 0}
                            onClick={() => move(position, position - 1)}
                        >
                            <ArrowUp className="h-4 w-4" />
                        </button>
                        <button
                            type="button"
                            className="rounded p-1 hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none disabled:opacity-40"
                            aria-label={`Move ${items[itemIndex]} down`}
                            disabled={disabled || position === list.length - 1}
                            onClick={() => move(position, position + 1)}
                        >
                            <ArrowDown className="h-4 w-4" />
                        </button>
                    </li>
                ))}
            </ol>
        );
    }

    if (question.type === 'numerical') {
        const units = options.units ?? [];
        return (
            <div className="grid gap-1">
                <input
                    aria-label="Your answer"
                    inputMode="decimal"
                    disabled={disabled}
                    className="h-10 w-full max-w-xs rounded-md border border-input bg-card px-3 text-sm focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
                    value={typeof answer === 'string' ? answer : ''}
                    onChange={(e) => onChange(e.target.value)}
                />
                {units.length ? (
                    <p className="text-xs text-muted-foreground">
                        Include a unit if you like: {units.map((unit) => unit.unit).join(', ')}.
                    </p>
                ) : null}
            </div>
        );
    }

    if (question.type === 'cloze' || question.type === 'drag_drop_text') {
        return <GapText question={question} answer={answer} onChange={onChange} disabled={disabled} />;
    }

    if (question.type === 'long_answer') {
        return <Essay question={question} answer={answer} onChange={onChange} disabled={disabled} />;
    }

    return null;
}

/** Prompt text with `{#n}` gaps rendered as inputs (cloze) or word pickers (drag into text). */
function GapText({
    question,
    answer,
    onChange,
    disabled,
}: {
    question: LearnerQuestion;
    answer: Answer | undefined;
    onChange: (answer: Answer) => void;
    disabled: boolean;
}) {
    const options = optionObject(question.options);
    const parts = question.prompt.split(/(\{#\d+\})/g);
    const gapCount = parts.filter((part) => /^\{#\d+\}$/.test(part)).length;
    const list: Array<number | string | null> = Array.from({ length: gapCount }, (_, i) => {
        const value = Array.isArray(answer) ? answer[i] : undefined;
        return value === undefined ? null : (value as number | string | null);
    });
    const [picked, setPicked] = useState<number | null>(null);

    const set = (gap: number, value: number | string | null) => {
        const next = [...list];
        next[gap] = value;
        onChange(next);
    };

    const words = options.choices ?? [];

    return (
        <div className="grid gap-3">
            {question.type === 'drag_drop_text' ? (
                <div className="flex flex-wrap gap-2" aria-label="Words to place">
                    {words.map((word, i) => (
                        <button
                            key={i}
                            type="button"
                            draggable={!disabled}
                            disabled={disabled}
                            onDragStart={(e) => e.dataTransfer.setData('text/plain', String(i))}
                            onClick={() => setPicked(picked === i ? null : i)}
                            aria-pressed={picked === i}
                            className={cn(
                                'rounded-md border px-2 py-1 text-sm focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none',
                                picked === i ? 'border-gold bg-accent' : 'bg-card hover:bg-muted',
                            )}
                        >
                            {word}
                        </button>
                    ))}
                </div>
            ) : null}
            <p className="text-sm leading-9">
                {parts.map((part, index) => {
                    const match = part.match(/^\{#(\d+)\}$/);
                    if (!match) return <Fragment key={index}>{part}</Fragment>;
                    const gap = Number(match[1]) - 1;
                    const value = list[gap];
                    if (question.type === 'drag_drop_text') {
                        return (
                            <span
                                key={index}
                                onDragOver={(e) => e.preventDefault()}
                                onDrop={(e) => {
                                    e.preventDefault();
                                    if (!disabled) set(gap, Number(e.dataTransfer.getData('text/plain')));
                                }}
                                className="mx-1 inline-block"
                            >
                                <Select
                                    aria-label={`Gap ${gap + 1}`}
                                    className="inline-block h-8 w-auto min-w-28"
                                    disabled={disabled}
                                    value={typeof value === 'number' ? value : ''}
                                    onClick={() => {
                                        if (picked !== null) {
                                            set(gap, picked);
                                            setPicked(null);
                                        }
                                    }}
                                    onChange={(e) => set(gap, e.target.value === '' ? null : Number(e.target.value))}
                                >
                                    <option value="">______</option>
                                    {words.map((word, i) => (
                                        <option key={i} value={i}>
                                            {word}
                                        </option>
                                    ))}
                                </Select>
                            </span>
                        );
                    }
                    const spec = options.parts?.[gap];
                    if (spec?.type === 'multi_choice') {
                        return (
                            <Select
                                key={index}
                                aria-label={`Gap ${gap + 1}`}
                                className="mx-1 inline-block h-8 w-auto min-w-28"
                                disabled={disabled}
                                value={typeof value === 'number' ? value : ''}
                                onChange={(e) => set(gap, e.target.value === '' ? null : Number(e.target.value))}
                            >
                                <option value="">Choose…</option>
                                {(spec.choices ?? []).map((choice, i) => (
                                    <option key={i} value={i}>
                                        {choice}
                                    </option>
                                ))}
                            </Select>
                        );
                    }
                    return (
                        <input
                            key={index}
                            aria-label={`Gap ${gap + 1}`}
                            inputMode={spec?.type === 'numerical' ? 'decimal' : undefined}
                            disabled={disabled}
                            className="mx-1 inline-block h-8 w-32 rounded-md border border-input bg-card px-2 text-sm focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
                            value={typeof value === 'string' ? value : value === null ? '' : String(value)}
                            onChange={(e) => set(gap, e.target.value)}
                        />
                    );
                })}
            </p>
        </div>
    );
}

export function countWords(text: string) {
    return text.split(/\s+/).filter((word) => /[\p{L}\p{N}]/u.test(word)).length;
}

function Essay({
    question,
    answer,
    onChange,
    disabled,
}: {
    question: LearnerQuestion;
    answer: Answer | undefined;
    onChange: (answer: Answer) => void;
    disabled: boolean;
}) {
    const options = optionObject(question.options);
    const text = typeof answer === 'string' ? answer : '';
    const words = countWords(text);
    const tooMany = options.max_words !== undefined && words > options.max_words;
    const tooFew = options.min_words !== undefined && words > 0 && words < options.min_words;

    return (
        <div className="grid gap-1">
            <Textarea
                aria-label="Your answer"
                className="min-h-40"
                disabled={disabled}
                value={text}
                onChange={(e) => onChange(e.target.value)}
            />
            <WordCount words={words} min={options.min_words} max={options.max_words} warn={tooMany || tooFew} />
        </div>
    );
}

export function WordCount({
    words,
    min,
    max,
    warn,
}: {
    words: number;
    min?: number | null;
    max?: number | null;
    warn?: boolean;
}): ReactNode {
    const limits = [min ? `at least ${min}` : null, max ? `at most ${max}` : null].filter(Boolean).join(', ');
    return (
        <p
            className={cn('text-xs tabular-nums', warn ? 'text-red-700 dark:text-red-300' : 'text-muted-foreground')}
            aria-live="polite"
        >
            {words} {words === 1 ? 'word' : 'words'}
            {limits ? ` (${limits})` : ''}
        </p>
    );
}
