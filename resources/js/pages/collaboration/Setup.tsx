import { Form, Link, router } from '@inertiajs/react';
import { ArrowLeft, ExternalLink, Settings2 } from 'lucide-react';
import { useState } from 'react';

import {
    ChoiceSetup,
    DatabaseSetup,
    FeedbackSetup,
    GlossarySetup,
    H5pSetup,
    WorkshopSetup,
    type SetupProps,
} from '@/components/collaboration/setup-panels';
import { Badge } from '@/components/ui/badge';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input, InputError, Select, Textarea } from '@/components/ui/form';
import AppLayout from '@/layouts/app-layout';

type Settings = Record<string, unknown>;

function toLocalInput(value: string | null) {
    if (!value) return '';
    const date = new Date(value);
    const offset = date.getTimezoneOffset() * 60_000;
    return new Date(date.getTime() - offset).toISOString().slice(0, 16);
}

function toIso(value: string) {
    return value ? new Date(value).toISOString() : null;
}

export default function Setup(props: SetupProps) {
    const { course, activity, details } = props;
    const [opens, setOpens] = useState(toLocalInput(activity.opens_at));
    const [closes, setCloses] = useState(toLocalInput(activity.closes_at));
    const [settings, setSettings] = useState<Settings>(activity.settings);
    const set = (key: string, value: unknown) => setSettings((current) => ({ ...current, [key]: value }));
    const text = (key: string, fallback = '') => {
        const value = settings[key];
        return typeof value === 'string' ? value : fallback;
    };
    const number = (key: string) => {
        const value = settings[key];
        return typeof value === 'number' ? value : '';
    };
    const flag = (key: string, label: string) => (
        <Checkbox label={label} checked={Boolean(settings[key])} onChange={(event) => set(key, event.target.checked)} />
    );

    return (
        <AppLayout title={`${activity.title} — set up`}>
            <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
                <Link
                    href={`/dashboard/courses/${course.slug}/curriculum`}
                    className="inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
                >
                    <ArrowLeft className="h-4 w-4" aria-hidden="true" /> {course.title}
                </Link>
                <div className="flex gap-2">
                    {activity.settings_url ? (
                        <LinkButton href={activity.settings_url} variant="outline" size="sm">
                            <Settings2 className="h-4 w-4" aria-hidden="true" /> Completion &amp; access
                        </LinkButton>
                    ) : null}
                    <a
                        href={activity.learner_url}
                        className="inline-flex h-8 items-center gap-1 rounded-md border px-3 text-xs hover:bg-muted"
                    >
                        View as learner <ExternalLink className="h-3 w-3" aria-hidden="true" />
                    </a>
                </div>
            </div>
            <div className="mb-6 flex flex-wrap items-center gap-3">
                <h1 className="font-serif text-[1.75rem] leading-[1.2] font-semibold sm:text-[2rem]">
                    {activity.title}
                </h1>
                <Badge variant="gold">{activity.kind_label}</Badge>
            </div>

            <div className="grid gap-6 xl:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
                <Card>
                    <CardHeader>
                        <CardTitle className="text-base">Settings</CardTitle>
                    </CardHeader>
                    <CardContent>
                        <Form
                            action={`/dashboard/courses/${course.slug}/collaboration/${activity.id}`}
                            method="put"
                            className="grid gap-4"
                            transform={(data) => ({
                                ...data,
                                opens_at: toIso(opens),
                                closes_at: toIso(closes),
                                settings: JSON.stringify(settings),
                            })}
                        >
                            {({ errors, processing }) => (
                                <>
                                    <Field label="Title" htmlFor="title" error={errors.title}>
                                        <Input id="title" name="title" defaultValue={activity.title} required />
                                    </Field>
                                    <Field label="Introduction (Markdown)" htmlFor="intro" error={errors.intro}>
                                        <Textarea
                                            id="intro"
                                            name="intro"
                                            rows={3}
                                            defaultValue={activity.intro ?? ''}
                                        />
                                    </Field>
                                    <div className="grid gap-4 sm:grid-cols-2">
                                        <Field label="Opens" htmlFor="opens_at" error={errors.opens_at}>
                                            <Input
                                                id="opens_at"
                                                type="datetime-local"
                                                value={opens}
                                                onChange={(event) => setOpens(event.target.value)}
                                            />
                                        </Field>
                                        <Field label="Closes" htmlFor="closes_at" error={errors.closes_at}>
                                            <Input
                                                id="closes_at"
                                                type="datetime-local"
                                                value={closes}
                                                onChange={(event) => setCloses(event.target.value)}
                                            />
                                        </Field>
                                    </div>

                                    {activity.kind === 'workshop' ? (
                                        <fieldset className="grid gap-3">
                                            <legend className="mb-1 text-sm font-medium">Peer assessment</legend>
                                            <Field label="Grading strategy" htmlFor="strategy">
                                                <Select
                                                    id="strategy"
                                                    value={text('strategy', 'accumulative')}
                                                    onChange={(event) => set('strategy', event.target.value)}
                                                >
                                                    <option value="accumulative">
                                                        Accumulative (scored, weighted criteria)
                                                    </option>
                                                    <option value="rubric">
                                                        Rubric (choose a level per criterion)
                                                    </option>
                                                    <option value="comments">Comments only (no grade)</option>
                                                </Select>
                                            </Field>
                                            <div className="grid gap-4 sm:grid-cols-2">
                                                <Field label="Reviewers per submission" htmlFor="reviewers">
                                                    <Input
                                                        id="reviewers"
                                                        type="number"
                                                        min={0}
                                                        max={10}
                                                        value={number('reviewers') === '' ? 3 : number('reviewers')}
                                                        onChange={(event) =>
                                                            set('reviewers', Number(event.target.value))
                                                        }
                                                    />
                                                </Field>
                                                <Field
                                                    label="Agreement strictness (1–5)"
                                                    htmlFor="strictness"
                                                    hint="How much disagreement with peers lowers the assessment grade."
                                                >
                                                    <Input
                                                        id="strictness"
                                                        type="number"
                                                        min={1}
                                                        max={5}
                                                        value={number('strictness') === '' ? 2 : number('strictness')}
                                                        onChange={(event) =>
                                                            set('strictness', Number(event.target.value))
                                                        }
                                                    />
                                                </Field>
                                            </div>
                                            {flag('self_assessment', 'Learners also assess their own submission')}
                                            {flag(
                                                'exclude_same_group',
                                                'Never allocate reviewers from the author’s group',
                                            )}
                                            {flag('anonymous_authors', 'Hide authors’ names from reviewers')}
                                            {flag('anonymous_reviewers', 'Hide reviewers’ names from authors')}
                                            {flag('use_examples', 'Show example submissions to learners')}
                                            <Field
                                                label="Submission instructions (Markdown)"
                                                htmlFor="instructions_submission"
                                            >
                                                <Textarea
                                                    id="instructions_submission"
                                                    rows={3}
                                                    value={text('instructions_submission', '')}
                                                    onChange={(event) =>
                                                        set('instructions_submission', event.target.value || null)
                                                    }
                                                />
                                            </Field>
                                            <Field
                                                label="Assessment instructions (Markdown)"
                                                htmlFor="instructions_assessment"
                                            >
                                                <Textarea
                                                    id="instructions_assessment"
                                                    rows={3}
                                                    value={text('instructions_assessment', '')}
                                                    onChange={(event) =>
                                                        set('instructions_assessment', event.target.value || null)
                                                    }
                                                />
                                            </Field>
                                        </fieldset>
                                    ) : null}
                                    {activity.kind === 'glossary' ? (
                                        <fieldset className="grid gap-2">
                                            <legend className="mb-1 text-sm font-medium">Glossary</legend>
                                            {flag('learner_entries', 'Learners can add entries')}
                                            {flag('approval_required', 'Learner entries need approval')}
                                            {flag('auto_link', 'Link terms automatically in lessons and pages')}
                                            {flag(
                                                'allow_ratings',
                                                'Learners rate entries (average rating becomes the grade)',
                                            )}
                                            {flag('allow_comments', 'Allow comments on entries')}
                                        </fieldset>
                                    ) : null}
                                    {activity.kind === 'wiki' ? (
                                        <fieldset className="grid gap-3">
                                            <legend className="mb-1 text-sm font-medium">Wiki</legend>
                                            <Field
                                                label="Wiki mode"
                                                htmlFor="wiki-mode"
                                                hint="Collaborative wikis follow the activity's group mode: one wiki per group in separate or visible groups."
                                            >
                                                <Select
                                                    id="wiki-mode"
                                                    value={text('mode', 'collaborative')}
                                                    onChange={(event) => set('mode', event.target.value)}
                                                >
                                                    <option value="collaborative">
                                                        Collaborative (everyone edits together)
                                                    </option>
                                                    <option value="individual">
                                                        Individual (each learner has their own)
                                                    </option>
                                                </Select>
                                            </Field>
                                            <Field label="First page" htmlFor="first-page">
                                                <Input
                                                    id="first-page"
                                                    value={text('first_page', 'Home')}
                                                    onChange={(event) => set('first_page', event.target.value)}
                                                />
                                            </Field>
                                        </fieldset>
                                    ) : null}
                                    {activity.kind === 'choice' ? (
                                        <fieldset className="grid gap-3">
                                            <legend className="mb-1 text-sm font-medium">Choice</legend>
                                            {flag('multiple', 'Allow more than one answer')}
                                            {flag('allow_update', 'Learners can change their answer')}
                                            {flag('limit_answers', 'Limit how many people can pick each option')}
                                            {flag('anonymous', 'Anonymous results (no names, even for teachers)')}
                                            <Field label="Show results to learners" htmlFor="show-results">
                                                <Select
                                                    id="show-results"
                                                    value={text('show_results', 'after_answer')}
                                                    onChange={(event) => set('show_results', event.target.value)}
                                                >
                                                    <option value="never">Never</option>
                                                    <option value="after_answer">After they answer</option>
                                                    <option value="after_close">After the choice closes</option>
                                                    <option value="always">Always</option>
                                                </Select>
                                            </Field>
                                        </fieldset>
                                    ) : null}
                                    {activity.kind === 'feedback' ? (
                                        <fieldset className="grid gap-2">
                                            <legend className="mb-1 text-sm font-medium">Feedback</legend>
                                            {flag('anonymous', 'Anonymous responses (names are never stored)')}
                                            {flag('multiple_submissions', 'Learners can respond more than once')}
                                            {flag(
                                                'results_to_learners',
                                                'Show the analysed results to learners after they respond',
                                            )}
                                        </fieldset>
                                    ) : null}
                                    {activity.kind === 'database' ? (
                                        <fieldset className="grid gap-3">
                                            <legend className="mb-1 text-sm font-medium">Database</legend>
                                            {flag('approval_required', 'Learner entries need approval')}
                                            {flag('allow_comments', 'Allow comments on entries')}
                                            {flag(
                                                'allow_ratings',
                                                'Learners rate entries (average rating becomes the grade)',
                                            )}
                                            <Field
                                                label="Maximum entries per learner"
                                                htmlFor="max-entries"
                                                hint="Leave empty for no limit."
                                            >
                                                <Input
                                                    id="max-entries"
                                                    type="number"
                                                    min={1}
                                                    value={
                                                        settings.max_entries === null ||
                                                        settings.max_entries === undefined
                                                            ? ''
                                                            : Number(settings.max_entries)
                                                    }
                                                    onChange={(event) =>
                                                        set(
                                                            'max_entries',
                                                            event.target.value === ''
                                                                ? null
                                                                : Number(event.target.value),
                                                        )
                                                    }
                                                />
                                            </Field>
                                            <TemplateOrder
                                                label="List view fields (in order)"
                                                fields={(details.fields ?? []).map((field) => ({
                                                    id: field.id,
                                                    name: field.name,
                                                }))}
                                                value={(settings.list_fields as number[] | undefined) ?? []}
                                                onChange={(value) => set('list_fields', value)}
                                            />
                                            <TemplateOrder
                                                label="Single view fields (in order)"
                                                fields={(details.fields ?? []).map((field) => ({
                                                    id: field.id,
                                                    name: field.name,
                                                }))}
                                                value={(settings.single_fields as number[] | undefined) ?? []}
                                                onChange={(value) => set('single_fields', value)}
                                            />
                                        </fieldset>
                                    ) : null}
                                    {activity.kind === 'h5p' ? (
                                        <Field
                                            label="Pass mark (%)"
                                            htmlFor="pass-mark"
                                            hint="Used when the content reports a score. Leave empty to use the content's own pass/fail."
                                        >
                                            <Input
                                                id="pass-mark"
                                                type="number"
                                                min={0}
                                                max={100}
                                                value={
                                                    settings.pass_mark === null || settings.pass_mark === undefined
                                                        ? ''
                                                        : Number(settings.pass_mark)
                                                }
                                                onChange={(event) =>
                                                    set(
                                                        'pass_mark',
                                                        event.target.value === '' ? null : Number(event.target.value),
                                                    )
                                                }
                                            />
                                        </Field>
                                    ) : null}
                                    <InputError message={errors.settings} />
                                    <div className="flex flex-wrap gap-2">
                                        <Button type="submit" disabled={processing}>
                                            Save settings
                                        </Button>
                                        <Button
                                            variant="destructive"
                                            onClick={() => {
                                                if (
                                                    window.confirm(
                                                        'Delete this activity and everything learners added to it?',
                                                    )
                                                ) {
                                                    router.delete(
                                                        `/dashboard/courses/${course.slug}/collaboration/${activity.id}`,
                                                    );
                                                }
                                            }}
                                        >
                                            Delete activity
                                        </Button>
                                    </div>
                                </>
                            )}
                        </Form>
                    </CardContent>
                </Card>

                <div className="grid content-start gap-6">
                    {activity.kind === 'workshop' ? <WorkshopSetup {...props} /> : null}
                    {activity.kind === 'glossary' ? <GlossarySetup {...props} /> : null}
                    {activity.kind === 'choice' ? <ChoiceSetup {...props} /> : null}
                    {activity.kind === 'feedback' ? <FeedbackSetup {...props} /> : null}
                    {activity.kind === 'database' ? <DatabaseSetup {...props} /> : null}
                    {activity.kind === 'h5p' ? <H5pSetup {...props} /> : null}
                    {activity.kind === 'wiki' ? (
                        <Card>
                            <CardHeader>
                                <CardTitle className="text-base">Pages</CardTitle>
                            </CardHeader>
                            <CardContent className="text-sm text-muted-foreground">
                                Learners and teachers create and edit pages from the wiki itself. Link pages with [[Page
                                title]]; every save keeps a version you can compare and restore.
                            </CardContent>
                        </Card>
                    ) : null}
                </div>
            </div>
        </AppLayout>
    );
}

function TemplateOrder({
    label,
    fields,
    value,
    onChange,
}: {
    label: string;
    fields: { id: number; name: string }[];
    value: number[];
    onChange: (value: number[]) => void;
}) {
    const selected = value.filter((id) => fields.some((field) => field.id === id));
    const rest = fields.filter((field) => !selected.includes(field.id));
    const move = (index: number, delta: number) => {
        const next = [...selected];
        const [item] = next.splice(index, 1);
        next.splice(index + delta, 0, item);
        onChange(next);
    };
    return (
        <div className="grid gap-1">
            <span className="text-sm font-medium">{label}</span>
            <p className="text-xs text-muted-foreground">Empty means every field, in field order.</p>
            <ol className="grid gap-1">
                {selected.map((id, index) => (
                    <li key={id} className="flex items-center gap-2 rounded border px-2 py-1 text-sm">
                        <span className="flex-1">{fields.find((field) => field.id === id)?.name}</span>
                        <Button
                            size="sm"
                            variant="ghost"
                            disabled={index === 0}
                            onClick={() => move(index, -1)}
                            aria-label="Move up"
                        >
                            ↑
                        </Button>
                        <Button
                            size="sm"
                            variant="ghost"
                            disabled={index === selected.length - 1}
                            onClick={() => move(index, 1)}
                            aria-label="Move down"
                        >
                            ↓
                        </Button>
                        <Button
                            size="sm"
                            variant="ghost"
                            onClick={() => onChange(selected.filter((item) => item !== id))}
                            aria-label="Remove"
                        >
                            ×
                        </Button>
                    </li>
                ))}
            </ol>
            {rest.length > 0 ? (
                <div className="flex flex-wrap gap-1">
                    {rest.map((field) => (
                        <Button
                            key={field.id}
                            size="sm"
                            variant="outline"
                            onClick={() => onChange([...selected, field.id])}
                        >
                            + {field.name}
                        </Button>
                    ))}
                </div>
            ) : null}
        </div>
    );
}
