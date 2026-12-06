import { Form } from '@inertiajs/react';
import { useState } from 'react';

import type { ModuleOption } from '@/components/course_structure/restriction-builder';
import { StructureNav, type StructureCourse } from '@/components/course_structure/structure-nav';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input, InputError, Select } from '@/components/ui/form';
import AppLayout from '@/layouts/app-layout';

interface Criteria {
    aggregation: 'all' | 'any';
    activities: number[];
    activity_aggregation: 'all' | 'any';
    min_grade: number | null;
    complete_on: string | null;
    duration_days: number | null;
    self_completion: boolean;
    teacher_mark: boolean;
}

interface Props {
    course: StructureCourse;
    criteria: Criteria | null;
    modules: ModuleOption[];
}

export default function CompletionCriteria({ course, criteria, modules }: Props) {
    const [custom, setCustom] = useState(criteria !== null);
    const [date, setDate] = useState(criteria?.complete_on?.slice(0, 10) ?? '');

    return (
        <AppLayout title={`${course.title} · Completion criteria`}>
            <StructureNav course={course} />
            <Form
                action={`/dashboard/courses/${course.slug}/completion`}
                method="put"
                className="grid max-w-3xl gap-6"
                transform={(data) => ({ ...data, custom, complete_on: date ? `${date}T00:00:00Z` : '' })}
            >
                {({ errors, processing }) => (
                    <>
                        <Card>
                            <CardHeader>
                                <CardTitle className="text-base">How learners complete this course</CardTitle>
                            </CardHeader>
                            <CardContent className="grid gap-3 text-sm">
                                <label className="flex items-start gap-2">
                                    <input
                                        type="radio"
                                        name="criteria-kind"
                                        checked={!custom}
                                        onChange={() => setCustom(false)}
                                        className="mt-1"
                                    />
                                    <span>
                                        <span className="font-medium">Default</span>
                                        <span className="block text-muted-foreground">
                                            Every tracked lesson, every required assessment, and every SCORM package
                                            attached to a lesson.
                                        </span>
                                    </span>
                                </label>
                                <label className="flex items-start gap-2">
                                    <input
                                        type="radio"
                                        name="criteria-kind"
                                        checked={custom}
                                        onChange={() => setCustom(true)}
                                        className="mt-1"
                                    />
                                    <span>
                                        <span className="font-medium">Custom criteria</span>
                                        <span className="block text-muted-foreground">
                                            Choose activities, a grade, dates, or manual sign-off.
                                        </span>
                                    </span>
                                </label>
                            </CardContent>
                        </Card>

                        {custom ? (
                            <Card>
                                <CardContent className="grid gap-5 pt-6">
                                    <Field label="Learners must meet" htmlFor="aggregation" error={errors.aggregation}>
                                        <Select
                                            id="aggregation"
                                            name="aggregation"
                                            defaultValue={criteria?.aggregation ?? 'all'}
                                        >
                                            <option value="all">All of the criteria below</option>
                                            <option value="any">Any one of the criteria below</option>
                                        </Select>
                                    </Field>

                                    <fieldset className="grid gap-2">
                                        <legend className="mb-1 text-sm font-medium">Activity completion</legend>
                                        <Select
                                            name="activity_aggregation"
                                            aria-label="Activities required"
                                            defaultValue={criteria?.activity_aggregation ?? 'all'}
                                            className="h-9 w-auto"
                                        >
                                            <option value="all">All selected activities</option>
                                            <option value="any">Any selected activity</option>
                                        </Select>
                                        <div className="grid max-h-72 gap-1 overflow-y-auto rounded-md border p-2">
                                            {modules.map((module) => (
                                                <Checkbox
                                                    key={module.id}
                                                    name="activities[]"
                                                    value={module.id}
                                                    defaultChecked={criteria?.activities.includes(module.id)}
                                                    label={
                                                        <span>
                                                            {module.title}{' '}
                                                            <span className="text-muted-foreground">
                                                                ({module.section})
                                                            </span>
                                                        </span>
                                                    }
                                                />
                                            ))}
                                            {modules.length === 0 ? (
                                                <p className="text-sm text-muted-foreground">No activities yet.</p>
                                            ) : null}
                                        </div>
                                        <InputError message={errors.activities} />
                                    </fieldset>

                                    <div className="grid gap-4 sm:grid-cols-3">
                                        <Field
                                            label="Minimum course grade (%)"
                                            htmlFor="min_grade"
                                            error={errors.min_grade}
                                        >
                                            <Input
                                                id="min_grade"
                                                name="min_grade"
                                                type="number"
                                                min={0}
                                                max={100}
                                                defaultValue={criteria?.min_grade ?? ''}
                                            />
                                        </Field>
                                        <Field
                                            label="Complete on date"
                                            htmlFor="complete_on"
                                            error={errors.complete_on}
                                        >
                                            <Input
                                                id="complete_on"
                                                type="date"
                                                value={date}
                                                onChange={(event) => setDate(event.target.value)}
                                            />
                                        </Field>
                                        <Field
                                            label="Days enrolled"
                                            htmlFor="duration_days"
                                            error={errors.duration_days}
                                        >
                                            <Input
                                                id="duration_days"
                                                name="duration_days"
                                                type="number"
                                                min={1}
                                                defaultValue={criteria?.duration_days ?? ''}
                                            />
                                        </Field>
                                    </div>

                                    <Checkbox
                                        name="self_completion"
                                        value="1"
                                        defaultChecked={criteria?.self_completion}
                                        label="Learners can mark the course complete themselves"
                                    />
                                    <Checkbox
                                        name="teacher_mark"
                                        value="1"
                                        defaultChecked={criteria?.teacher_mark}
                                        label="A teacher must mark each learner complete"
                                    />
                                </CardContent>
                            </Card>
                        ) : null}

                        <div>
                            <Button type="submit" disabled={processing}>
                                Save completion criteria
                            </Button>
                        </div>
                    </>
                )}
            </Form>
        </AppLayout>
    );
}
