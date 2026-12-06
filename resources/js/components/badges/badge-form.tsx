import { Form } from '@inertiajs/react';
import { Plus, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { Button } from '@/components/ui/button';
import { Field, Input, Select, Textarea } from '@/components/ui/form';

import type { BadgeClass, Choice, CriteriaOptions, Criterion } from './types';

const kinds: { value: Criterion['type']; label: string }[] = [
    { value: 'course_completion', label: 'Complete a course' },
    { value: 'courses_completed', label: 'Complete N courses from a set' },
    { value: 'assessment_passed', label: 'Pass an assessment' },
    { value: 'competency_proficient', label: 'Become proficient in a competency' },
    { value: 'cohort_member', label: 'Join a cohort' },
    { value: 'manual', label: 'Awarded by a person' },
];

function blank(type: Criterion['type'], options: CriteriaOptions): Criterion {
    const first = (list: Choice[]) => list[0]?.id ?? 0;
    switch (type) {
        case 'course_completion':
            return { type, course_id: first(options.courses) };
        case 'courses_completed':
            return { type, course_ids: [], count: 1 };
        case 'assessment_passed':
            return { type, assessment_id: first(options.assessments), min_score: null };
        case 'competency_proficient':
            return { type, competency_id: first(options.competencies) };
        case 'cohort_member':
            return { type, cohort_id: first(options.cohorts) };
        case 'manual':
            return { type, roles: ['owner', 'admin'] };
    }
}

function ChoiceSelect({
    id,
    label,
    choices,
    value,
    onChange,
}: {
    id: string;
    label: string;
    choices: Choice[];
    value: number;
    onChange: (value: number) => void;
}) {
    return (
        <Field label={label} htmlFor={id}>
            <Select id={id} value={value || ''} onChange={(event) => onChange(Number(event.target.value))}>
                {choices.length === 0 ? <option value="">Nothing available yet</option> : null}
                {choices.map((choice) => (
                    <option key={choice.id} value={choice.id}>
                        {choice.label}
                    </option>
                ))}
            </Select>
        </Field>
    );
}

function CriterionFields({
    criterion,
    index,
    options,
    onChange,
}: {
    criterion: Criterion;
    index: number;
    options: CriteriaOptions;
    onChange: (criterion: Criterion) => void;
}) {
    const id = (name: string) => `criterion-${index}-${name}`;
    switch (criterion.type) {
        case 'course_completion':
            return (
                <ChoiceSelect
                    id={id('course')}
                    label="Course"
                    choices={options.courses}
                    value={criterion.course_id}
                    onChange={(course_id) => onChange({ ...criterion, course_id })}
                />
            );
        case 'courses_completed':
            return (
                <div className="grid gap-3 sm:grid-cols-[1fr_8rem]">
                    <fieldset className="grid gap-1.5">
                        <legend className="mb-1 text-sm font-medium">Courses</legend>
                        <div className="grid max-h-40 gap-1 overflow-y-auto rounded-md border p-2">
                            {options.courses.map((course) => (
                                <label key={course.id} className="flex items-center gap-2 text-sm">
                                    <input
                                        type="checkbox"
                                        checked={criterion.course_ids.includes(course.id)}
                                        onChange={(event) =>
                                            onChange({
                                                ...criterion,
                                                course_ids: event.target.checked
                                                    ? [...criterion.course_ids, course.id]
                                                    : criterion.course_ids.filter((value) => value !== course.id),
                                            })
                                        }
                                    />
                                    {course.label}
                                </label>
                            ))}
                        </div>
                    </fieldset>
                    <Field label="How many" htmlFor={id('count')}>
                        <Input
                            id={id('count')}
                            type="number"
                            min={1}
                            max={Math.max(1, criterion.course_ids.length)}
                            value={criterion.count}
                            onChange={(event) => onChange({ ...criterion, count: Number(event.target.value) })}
                        />
                    </Field>
                </div>
            );
        case 'assessment_passed':
            return (
                <div className="grid gap-3 sm:grid-cols-[1fr_8rem]">
                    <ChoiceSelect
                        id={id('assessment')}
                        label="Assessment"
                        choices={options.assessments}
                        value={criterion.assessment_id}
                        onChange={(assessment_id) => onChange({ ...criterion, assessment_id })}
                    />
                    <Field label="Minimum grade %" htmlFor={id('min')}>
                        <Input
                            id={id('min')}
                            type="number"
                            min={0}
                            max={100}
                            placeholder="Pass mark"
                            value={criterion.min_score ?? ''}
                            onChange={(event) =>
                                onChange({
                                    ...criterion,
                                    min_score: event.target.value === '' ? null : Number(event.target.value),
                                })
                            }
                        />
                    </Field>
                </div>
            );
        case 'competency_proficient':
            return (
                <ChoiceSelect
                    id={id('competency')}
                    label="Competency"
                    choices={options.competencies}
                    value={criterion.competency_id}
                    onChange={(competency_id) => onChange({ ...criterion, competency_id })}
                />
            );
        case 'cohort_member':
            return (
                <ChoiceSelect
                    id={id('cohort')}
                    label="Cohort"
                    choices={options.cohorts}
                    value={criterion.cohort_id}
                    onChange={(cohort_id) => onChange({ ...criterion, cohort_id })}
                />
            );
        case 'manual':
            return (
                <fieldset>
                    <legend className="mb-1 text-sm font-medium">Roles that may award it</legend>
                    <div className="flex flex-wrap gap-4">
                        {options.roles.map((role) => (
                            <label key={role} className="flex items-center gap-2 text-sm capitalize">
                                <input
                                    type="checkbox"
                                    checked={criterion.roles.includes(role)}
                                    onChange={(event) =>
                                        onChange({
                                            ...criterion,
                                            roles: event.target.checked
                                                ? [...criterion.roles, role]
                                                : criterion.roles.filter((value) => value !== role),
                                        })
                                    }
                                />
                                {role}
                            </label>
                        ))}
                    </div>
                </fieldset>
            );
    }
}

/** Create or edit a badge class. Criteria are edited as structured rows and sent as JSON. */
export function BadgeForm({
    action,
    method,
    options,
    badge,
    submitLabel,
    defaultCriterion,
}: {
    action: string;
    method: 'post' | 'put';
    options: CriteriaOptions;
    badge?: BadgeClass;
    submitLabel: string;
    defaultCriterion?: Criterion;
}) {
    const [criteria, setCriteria] = useState<Criterion[]>(
        badge?.criteria ?? [defaultCriterion ?? blank('course_completion', options)],
    );
    const update = (index: number, criterion: Criterion) =>
        setCriteria((current) => current.map((item, position) => (position === index ? criterion : item)));

    return (
        <Form action={action} method={method} className="grid gap-4" resetOnSuccess={method === 'post'}>
            {({ errors, processing }) => (
                <>
                    <div className="grid gap-4 md:grid-cols-2">
                        <Field label="Badge name" htmlFor="badge-name" error={errors.name}>
                            <Input id="badge-name" name="name" defaultValue={badge?.name} maxLength={120} required />
                        </Field>
                        <Field label="Status" htmlFor="badge-status" error={errors.status}>
                            <Select id="badge-status" name="status" defaultValue={badge?.status ?? 'active'}>
                                <option value="active">Active — awards automatically</option>
                                <option value="draft">Draft — not awarded yet</option>
                                <option value="archived">Archived — no new awards</option>
                            </Select>
                        </Field>
                    </div>
                    <Field label="Description" htmlFor="badge-description" error={errors.description}>
                        <Textarea
                            id="badge-description"
                            name="description"
                            defaultValue={badge?.description}
                            rows={2}
                            maxLength={2000}
                            required
                        />
                    </Field>
                    <Field
                        label="How to earn it"
                        htmlFor="badge-narrative"
                        error={errors.criteria_narrative}
                        hint="Shown on the public verification page."
                    >
                        <Textarea
                            id="badge-narrative"
                            name="criteria_narrative"
                            defaultValue={badge?.criteria_narrative ?? ''}
                            rows={2}
                            maxLength={4000}
                        />
                    </Field>

                    <fieldset className="grid gap-3 rounded-lg border p-4">
                        <legend className="px-1 text-sm font-semibold">Criteria</legend>
                        <input type="hidden" name="criteria" value={JSON.stringify(criteria)} />
                        <div className="flex flex-wrap items-center gap-2 text-sm">
                            <label htmlFor="badge-aggregation">Award when the learner meets</label>
                            <Select
                                id="badge-aggregation"
                                name="aggregation"
                                defaultValue={badge?.aggregation ?? 'all'}
                                className="w-auto"
                            >
                                <option value="all">all of these</option>
                                <option value="any">any of these</option>
                            </Select>
                        </div>
                        {criteria.map((criterion, index) => (
                            <div key={index} className="grid gap-3 rounded-md bg-muted/50 p-3">
                                <div className="flex items-end gap-2">
                                    <Field
                                        label={`Criterion ${index + 1}`}
                                        htmlFor={`criterion-${index}-type`}
                                        className="flex-1"
                                    >
                                        <Select
                                            id={`criterion-${index}-type`}
                                            value={criterion.type}
                                            onChange={(event) =>
                                                update(index, blank(event.target.value as Criterion['type'], options))
                                            }
                                        >
                                            {kinds.map((kind) => (
                                                <option key={kind.value} value={kind.value}>
                                                    {kind.label}
                                                </option>
                                            ))}
                                        </Select>
                                    </Field>
                                    {criteria.length > 1 ? (
                                        <Button
                                            variant="ghost"
                                            size="icon"
                                            aria-label={`Remove criterion ${index + 1}`}
                                            onClick={() =>
                                                setCriteria((current) =>
                                                    current.filter((_, position) => position !== index),
                                                )
                                            }
                                        >
                                            <Trash2 className="h-4 w-4" />
                                        </Button>
                                    ) : null}
                                </div>
                                <CriterionFields
                                    criterion={criterion}
                                    index={index}
                                    options={options}
                                    onChange={(next) => update(index, next)}
                                />
                            </div>
                        ))}
                        {errors.criteria ? (
                            <p className="text-sm text-destructive" role="alert">
                                {errors.criteria}
                            </p>
                        ) : null}
                        <div>
                            <Button
                                variant="outline"
                                size="sm"
                                onClick={() =>
                                    setCriteria((current) => [...current, blank('course_completion', options)])
                                }
                                disabled={criteria.length >= 20}
                            >
                                <Plus className="h-4 w-4" aria-hidden="true" /> Add criterion
                            </Button>
                        </div>
                    </fieldset>

                    <div className="grid gap-4 md:grid-cols-2">
                        <Field
                            label="Expires after (days)"
                            htmlFor="badge-expiry"
                            error={errors.expiry_days}
                            hint="Leave blank for badges that never expire."
                        >
                            <Input
                                id="badge-expiry"
                                name="expiry_days"
                                type="number"
                                min={1}
                                max={3650}
                                defaultValue={badge?.expiry_days ?? ''}
                            />
                        </Field>
                        <Field
                            label="Image"
                            htmlFor="badge-image"
                            error={errors.image}
                            hint="PNG or SVG, up to 1 MB. Without one we draw a medallion."
                        >
                            <Input
                                id="badge-image"
                                name="image"
                                type="file"
                                accept="image/png,image/svg+xml"
                                className="py-1.5"
                            />
                        </Field>
                    </div>
                    <div>
                        <Button type="submit" disabled={processing}>
                            {submitLabel}
                        </Button>
                    </div>
                </>
            )}
        </Form>
    );
}
