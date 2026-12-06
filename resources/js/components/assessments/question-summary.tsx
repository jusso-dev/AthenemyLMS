import { Check } from 'lucide-react';

import { Badge } from '@/components/ui/badge';

import { questionTypeLabels, type AuthoredQuestion } from './types';

/** A compact read-only view of a question and its answer key, for teachers. */
export function QuestionSummary({ question, index }: { question: AuthoredQuestion; index: number }) {
    const correct = new Set(question.correct_answers.map(String));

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
            {question.options.length ? (
                <ul className="grid gap-1 text-sm">
                    {question.options.map((option, i) => (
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
                <p className="text-sm text-muted-foreground">Accepts: {question.correct_answers.join(' · ')}</p>
            ) : null}
            {question.explanation ? (
                <p className="text-xs text-muted-foreground">Explanation: {question.explanation}</p>
            ) : null}
        </div>
    );
}
