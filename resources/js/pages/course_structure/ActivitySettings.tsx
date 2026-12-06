import { Form } from '@inertiajs/react';
import { ExternalLink } from 'lucide-react';
import { useState } from 'react';

import { ActivityIcon } from '@/components/course_structure/activity-icon';
import {
    emptyRestriction,
    RestrictionBuilder,
    serializeRestriction,
    type ModuleOption,
    type NamedOption,
    type Restriction,
} from '@/components/course_structure/restriction-builder';
import { StructureNav, type StructureCourse } from '@/components/course_structure/structure-nav';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input, InputError, Select, Textarea } from '@/components/ui/form';
import AppLayout from '@/layouts/app-layout';

interface Rule {
    mode: 'none' | 'manual' | 'automatic';
    view: boolean;
    native: boolean;
    grade: boolean;
    pass: boolean;
    posts: number | null;
    attendance: boolean;
    entries: number | null;
}

interface Props {
    course: StructureCourse;
    activity: {
        id: number;
        kind: string;
        kind_label: string;
        icon: string;
        title: string;
        name: string | null;
        visible: boolean;
        indent: number;
        available_from: string | null;
        available_until: string | null;
        completion: Rule;
        completion_expected_at: string | null;
        restrictions: Restriction | null;
        group_mode: string | null;
        signals: string[];
        teacher_url: string | null;
        learner_url: string;
        content: { intro: string | null; body?: string; url?: string } | null;
    };
    modules: ModuleOption[];
    groups: NamedOption[];
    groupings: NamedOption[];
}

function toLocalInput(value: string | null) {
    if (!value) return '';
    const date = new Date(value);
    const offset = date.getTimezoneOffset() * 60_000;
    return new Date(date.getTime() - offset).toISOString().slice(0, 16);
}

function toIso(local: string) {
    return local ? new Date(local).toISOString().replace(/\.\d{3}Z$/, 'Z') : '';
}

export default function ActivitySettings({ course, activity, modules, groups, groupings }: Props) {
    const [rule, setRule] = useState<Restriction>(activity.restrictions ?? emptyRestriction);
    const [mode, setMode] = useState<Rule['mode']>(activity.completion.mode);
    const [from, setFrom] = useState(toLocalInput(activity.available_from));
    const [until, setUntil] = useState(toLocalInput(activity.available_until));
    const [expected, setExpected] = useState(toLocalInput(activity.completion_expected_at));
    const supports = (signal: string) => activity.signals.includes(signal);
    const editableTitle = ['page', 'url', 'forum'].includes(activity.kind);

    return (
        <AppLayout title={`${activity.title} · Settings`}>
            <StructureNav course={course} />
            <div className="mb-6 flex flex-wrap items-center justify-between gap-3">
                <h1 className="flex items-center gap-2 font-serif text-2xl font-semibold">
                    <ActivityIcon name={activity.icon} className="h-5 w-5 text-primary" />
                    {activity.title}
                    <span className="text-sm font-normal text-muted-foreground">{activity.kind_label}</span>
                </h1>
                <div className="flex gap-2">
                    {activity.teacher_url ? (
                        <LinkButton href={activity.teacher_url} variant="outline" size="sm">
                            Edit content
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

            <Form
                action={`/dashboard/courses/${course.slug}/activities/${activity.id}`}
                method="put"
                className="grid gap-6 lg:grid-cols-2"
                transform={(data) => ({
                    ...data,
                    available_from: toIso(from),
                    available_until: toIso(until),
                    completion_expected_at: toIso(expected),
                    restrictions: serializeRestriction(rule),
                })}
            >
                {({ errors, processing }) => (
                    <>
                        <Card>
                            <CardHeader>
                                <CardTitle className="text-base">General</CardTitle>
                            </CardHeader>
                            <CardContent className="grid gap-4">
                                {editableTitle ? (
                                    <Field label="Title" htmlFor="title" error={errors.title}>
                                        <Input id="title" name="title" defaultValue={activity.title} />
                                    </Field>
                                ) : null}
                                {activity.kind === 'url' ? (
                                    <Field label="Web address" htmlFor="url" error={errors.url}>
                                        <Input id="url" name="url" type="url" defaultValue={activity.content?.url} />
                                    </Field>
                                ) : null}
                                {activity.kind === 'page' || activity.kind === 'url' ? (
                                    <Field label="Introduction" htmlFor="intro" error={errors.intro}>
                                        <Textarea
                                            id="intro"
                                            name="intro"
                                            rows={2}
                                            defaultValue={activity.content?.intro ?? ''}
                                        />
                                    </Field>
                                ) : null}
                                {activity.kind === 'page' ? (
                                    <Field label="Page content (Markdown)" htmlFor="body" error={errors.body}>
                                        <Textarea
                                            id="body"
                                            name="body"
                                            rows={12}
                                            defaultValue={activity.content?.body ?? ''}
                                        />
                                    </Field>
                                ) : null}
                                <Checkbox
                                    name="visible"
                                    value="1"
                                    defaultChecked={activity.visible}
                                    label="Visible to learners"
                                />
                                <Field label="Indent" htmlFor="indent" error={errors.indent}>
                                    <Select id="indent" name="indent" defaultValue={activity.indent}>
                                        {[0, 1, 2, 3].map((level) => (
                                            <option key={level} value={level}>
                                                {level === 0 ? 'None' : `${level} level${level > 1 ? 's' : ''}`}
                                            </option>
                                        ))}
                                    </Select>
                                </Field>
                                <div className="grid gap-4 sm:grid-cols-2">
                                    <Field label="Opens" htmlFor="available_from" error={errors.available_from}>
                                        <Input
                                            id="available_from"
                                            type="datetime-local"
                                            value={from}
                                            onChange={(event) => setFrom(event.target.value)}
                                        />
                                    </Field>
                                    <Field label="Closes" htmlFor="available_until" error={errors.available_until}>
                                        <Input
                                            id="available_until"
                                            type="datetime-local"
                                            value={until}
                                            onChange={(event) => setUntil(event.target.value)}
                                        />
                                    </Field>
                                </div>
                                {course.group_mode_forced ? (
                                    <p className="text-sm text-muted-foreground">
                                        Group mode is set for the whole course ({course.group_mode}).
                                    </p>
                                ) : (
                                    <Field label="Group mode" htmlFor="group_mode" error={errors.group_mode}>
                                        <Select
                                            id="group_mode"
                                            name="group_mode"
                                            defaultValue={activity.group_mode ?? ''}
                                        >
                                            <option value="">Course default ({course.group_mode})</option>
                                            <option value="none">No groups</option>
                                            <option value="separate">Separate groups</option>
                                            <option value="visible">Visible groups</option>
                                        </Select>
                                    </Field>
                                )}
                            </CardContent>
                        </Card>

                        <div className="grid content-start gap-6">
                            <Card>
                                <CardHeader>
                                    <CardTitle className="text-base">Completion</CardTitle>
                                </CardHeader>
                                <CardContent className="grid gap-4">
                                    <Field
                                        label="Completion tracking"
                                        htmlFor="completion_mode"
                                        error={errors.completion_mode}
                                    >
                                        <Select
                                            id="completion_mode"
                                            name="completion_mode"
                                            value={mode}
                                            onChange={(event) => setMode(event.target.value as Rule['mode'])}
                                        >
                                            <option value="none">Don't track completion</option>
                                            <option value="manual">Learners mark it done themselves</option>
                                            <option value="automatic">Complete when conditions are met</option>
                                        </Select>
                                    </Field>
                                    {mode === 'automatic' ? (
                                        <fieldset className="grid gap-2">
                                            <legend className="mb-1 text-sm font-medium">Learners must…</legend>
                                            {supports('view') ? (
                                                <Checkbox
                                                    name="completion_view"
                                                    value="1"
                                                    defaultChecked={activity.completion.view}
                                                    label="View it"
                                                />
                                            ) : null}
                                            {supports('native') ? (
                                                <Checkbox
                                                    name="completion_native"
                                                    value="1"
                                                    defaultChecked={activity.completion.native}
                                                    label="Finish it (the activity reports completion)"
                                                />
                                            ) : null}
                                            {supports('grade') ? (
                                                <Checkbox
                                                    name="completion_grade"
                                                    value="1"
                                                    defaultChecked={activity.completion.grade}
                                                    label="Receive a grade"
                                                />
                                            ) : null}
                                            {supports('pass') ? (
                                                <Checkbox
                                                    name="completion_pass"
                                                    value="1"
                                                    defaultChecked={activity.completion.pass}
                                                    label="Achieve a passing grade"
                                                />
                                            ) : null}
                                            {supports('attendance') ? (
                                                <Checkbox
                                                    name="completion_attendance"
                                                    value="1"
                                                    defaultChecked={activity.completion.attendance}
                                                    label="Attend the session"
                                                />
                                            ) : null}
                                            {supports('entries') ? (
                                                <Field
                                                    label="Contributions (entries, records or page edits)"
                                                    htmlFor="completion_entries"
                                                    error={errors.completion_entries}
                                                >
                                                    <Input
                                                        id="completion_entries"
                                                        name="completion_entries"
                                                        type="number"
                                                        min={1}
                                                        max={1000}
                                                        defaultValue={activity.completion.entries ?? ''}
                                                    />
                                                </Field>
                                            ) : null}
                                            {supports('posts') ? (
                                                <Field
                                                    label="Posts in the course discussions"
                                                    htmlFor="completion_posts"
                                                    error={errors.completion_posts}
                                                >
                                                    <Input
                                                        id="completion_posts"
                                                        name="completion_posts"
                                                        type="number"
                                                        min={1}
                                                        max={100}
                                                        defaultValue={activity.completion.posts ?? ''}
                                                    />
                                                </Field>
                                            ) : null}
                                        </fieldset>
                                    ) : null}
                                    {mode !== 'none' ? (
                                        <Field
                                            label="Expect completion by"
                                            htmlFor="completion_expected_at"
                                            hint="Shown to learners and on their calendar timeline."
                                            error={errors.completion_expected_at}
                                        >
                                            <Input
                                                id="completion_expected_at"
                                                type="datetime-local"
                                                value={expected}
                                                onChange={(event) => setExpected(event.target.value)}
                                            />
                                        </Field>
                                    ) : null}
                                </CardContent>
                            </Card>

                            <Card>
                                <CardHeader>
                                    <CardTitle className="text-base">Restrict access</CardTitle>
                                </CardHeader>
                                <CardContent className="grid gap-2">
                                    <RestrictionBuilder
                                        value={rule}
                                        onChange={setRule}
                                        options={{ modules, groups, groupings }}
                                    />
                                    <InputError message={errors.restrictions} />
                                </CardContent>
                            </Card>

                            <div>
                                <Button type="submit" disabled={processing}>
                                    Save settings
                                </Button>
                            </div>
                        </div>
                    </>
                )}
            </Form>
        </AppLayout>
    );
}
