import { Form, router } from '@inertiajs/react';

import {
    ActivityShell,
    BarChart,
    type ActivityRef,
    type CourseRef,
    type Frame,
} from '@/components/collaboration/shell';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { InputError } from '@/components/ui/form';
import { useT } from '@/i18n';

interface Props {
    course: CourseRef;
    activity: ActivityRef;
    settings: {
        multiple: boolean;
        allow_update: boolean;
        anonymous: boolean;
        show_results: string;
        limit_answers: boolean;
    };
    options: { id: number; text: string; full: boolean; remaining: number | null }[];
    mine: number[];
    open: boolean;
    can_answer: boolean;
    results: { id: number; text: string; count: number; names: string[] }[] | null;
    frame: Frame;
}

export default function Choice({ course, activity, settings, options, mine, open, can_answer, results, frame }: Props) {
    const t = useT();

    return (
        <ActivityShell course={course} activity={activity} frame={frame}>
            <div className="grid gap-6">
                <Card>
                    <CardHeader>
                        <CardTitle className="text-base">
                            {mine.length > 0 ? t('collaboration.choice.your_answer') : t('collaboration.choice.answer')}
                        </CardTitle>
                        <p className="text-xs text-muted-foreground">
                            {settings.anonymous ? t('collaboration.choice.anonymous') : t('collaboration.choice.named')}
                        </p>
                    </CardHeader>
                    <CardContent>
                        <Form
                            action={`${activity.learner_url}/answers`}
                            method="post"
                            className="grid gap-3"
                            options={{ preserveScroll: true }}
                        >
                            {({ errors, processing }) => (
                                <>
                                    <fieldset className="grid gap-2" disabled={!can_answer}>
                                        <legend className="sr-only">{activity.title}</legend>
                                        {options.map((option) => (
                                            <label
                                                key={option.id}
                                                className="flex items-center gap-2 rounded-md border p-3 text-sm has-[:checked]:border-gold has-[:checked]:bg-accent"
                                            >
                                                <input
                                                    type={settings.multiple ? 'checkbox' : 'radio'}
                                                    name="options[]"
                                                    value={option.id}
                                                    defaultChecked={mine.includes(option.id)}
                                                    disabled={option.full}
                                                />
                                                <span className="flex-1">{option.text}</span>
                                                {option.full ? (
                                                    <span className="text-xs text-muted-foreground">
                                                        {t('collaboration.choice.full')}
                                                    </span>
                                                ) : option.remaining !== null ? (
                                                    <span className="text-xs text-muted-foreground">
                                                        {t('collaboration.choice.remaining', {
                                                            count: option.remaining,
                                                        })}
                                                    </span>
                                                ) : null}
                                            </label>
                                        ))}
                                    </fieldset>
                                    <InputError message={errors.options} />
                                    {can_answer ? (
                                        <div className="flex gap-2">
                                            <Button type="submit" disabled={processing}>
                                                {mine.length > 0
                                                    ? t('collaboration.choice.update')
                                                    : t('collaboration.choice.save')}
                                            </Button>
                                            {mine.length > 0 && settings.allow_update ? (
                                                <Button
                                                    variant="ghost"
                                                    onClick={() =>
                                                        router.delete(`${activity.learner_url}/answers`, {
                                                            preserveScroll: true,
                                                        })
                                                    }
                                                >
                                                    {t('collaboration.choice.remove')}
                                                </Button>
                                            ) : null}
                                        </div>
                                    ) : (
                                        <p className="text-sm text-muted-foreground">
                                            {!open
                                                ? t('collaboration.choice.closed')
                                                : t('collaboration.choice.answered')}
                                        </p>
                                    )}
                                </>
                            )}
                        </Form>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle className="text-base">{t('collaboration.choice.results')}</CardTitle>
                    </CardHeader>
                    <CardContent>
                        {results ? (
                            <div className="grid gap-4">
                                <BarChart
                                    title={activity.title}
                                    bars={results.map((result) => ({ label: result.text, count: result.count }))}
                                />
                                {results.some((result) => result.names.length > 0) ? (
                                    <ul className="grid gap-1 text-sm">
                                        {results.map((result) => (
                                            <li key={result.id}>
                                                <span className="font-medium">{result.text}:</span>{' '}
                                                {result.names.join(', ') || '—'}
                                            </li>
                                        ))}
                                    </ul>
                                ) : null}
                            </div>
                        ) : (
                            <p className="text-sm text-muted-foreground">
                                {t(`collaboration.choice.results_${settings.show_results}`)}
                            </p>
                        )}
                    </CardContent>
                </Card>
            </div>
        </ActivityShell>
    );
}
