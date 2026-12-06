import { Check } from 'lucide-react';

import { Badge } from '@/components/ui/badge';

import { optionList, optionObject, questionTypeLabels, type AuthoredQuestion } from './types';

/** A compact read-only view of a question and its answer key, for teachers. */
export function QuestionSummary({ question, index }: { question: AuthoredQuestion; index: number }) {
    const correct = new Set(question.correct_answers.map(String));
    const list = optionList(question.options);
    const object = optionObject(question.options);
    const key = question.correct_answers as Array<number | Record<string, unknown>>;

    return (
        <div className="grid gap-2">
            <div className="flex flex-wrap items-center gap-2">
                <span className="text-sm font-semibold">Q{index + 1}.</span>
                <Badge variant="secondary">{questionTypeLabels[question.type]}</Badge>
                <Badge variant="outline">
                    {question.points} {question.points === 1 ? 'pt' : 'pts'}
                </Badge>
            </div>
            <p className="text-sm whitespace-pre-wrap">{question.prompt}</p>
            {question.type === 'matching' ? (
                <ul className="grid gap-1 text-sm">
                    {(object.stems ?? []).map((stem, i) => (
                        <li key={i}>
                            {stem} → <span className="font-medium">{object.choices?.[Number(key[i])]}</span>
                        </li>
                    ))}
                </ul>
            ) : null}
            {question.type === 'ordering' ? (
                <ol className="list-inside list-decimal text-sm">
                    {(object.items ?? []).map((item, i) => (
                        <li key={i}>{item}</li>
                    ))}
                </ol>
            ) : null}
            {question.type === 'drag_drop_text' ? (
                <p className="text-sm text-muted-foreground">Words: {(object.choices ?? []).join(' · ')}</p>
            ) : null}
            {question.type === 'numerical' ? (
                <p className="text-sm text-muted-foreground">
                    Answer: {String((key[0] as { value?: number })?.value ?? '')} ±{' '}
                    {String((key[0] as { tolerance?: number })?.tolerance ?? 0)}
                    {object.units?.length ? ` · units ${object.units.map((u) => u.unit).join(', ')}` : ''}
                </p>
            ) : null}
            {list.length ? (
                <ul className="grid gap-1 text-sm">
                    {list.map((option, i) => (
                        <li key={i} className="flex items-center gap-2">
                            {correct.has(String(i)) ? (
                                <Check className="h-4 w-4 text-emerald-600" aria-label="Correct" />
                            ) : (
                                <span className="h-4 w-4" aria-hidden="true" />
                            )}
                            <span className={correct.has(String(i)) ? 'font-medium' : 'text-muted-foreground'}>
                                {option}
                            </span>
                        </li>
                    ))}
                </ul>
            ) : null}
            {question.type === 'short_answer' ? (
                <p className="text-sm text-muted-foreground">
                    Accepts:{' '}
                    {question.correct_answers.map((answer) => (typeof answer === 'string' ? answer : '')).join(' · ')}
                </p>
            ) : null}
            {question.explanation ? (
                <p className="text-xs text-muted-foreground">Explanation: {question.explanation}</p>
            ) : null}
        </div>
    );
}
