import { Form } from '@inertiajs/react';
import { useState } from 'react';

import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input, Select, Textarea } from '@/components/ui/form';

import type { CategoryOption, Course, OrganizationOption } from './types';

const levels = ['Beginner', 'Intermediate', 'Advanced', 'All levels'];
const currencies = ['usd', 'aud', 'nzd', 'eur', 'gbp', 'cad'];

export function slugify(text: string) {
    return text
        .normalize('NFKD')
        .replace(/[\u0300-\u036f]/g, '')
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-+|-+$/g, '')
        .slice(0, 120);
}

function dateOnly(value: string | null | undefined) {
    return value ? value.slice(0, 10) : '';
}

export function CourseForm({
    action,
    method,
    course,
    enrollmentKey,
    organizations,
    categories,
    submitLabel,
}: {
    action: string;
    method: 'post' | 'put';
    course?: Course;
    enrollmentKey?: string | null;
    organizations: OrganizationOption[];
    categories: CategoryOption[];
    submitLabel: string;
}) {
    const [title, setTitle] = useState(course?.title ?? '');
    const [slug, setSlug] = useState(course?.slug ?? '');
    const [slugTouched, setSlugTouched] = useState(Boolean(course));
    const [organizationId, setOrganizationId] = useState(course?.organization_id ? String(course.organization_id) : '');
    const visibleCategories = categories.filter(
        (category) => category.organization_id === null || String(category.organization_id) === organizationId,
    );

    return (
        <Form action={action} method={method} className="grid gap-6" options={{ preserveScroll: true }}>
            {({ errors, processing }) => (
                <>
                    <Card>
                        <CardHeader>
                            <CardTitle>Basics</CardTitle>
                            <CardDescription>What learners see in the catalogue.</CardDescription>
                        </CardHeader>
                        <CardContent className="grid gap-4 sm:grid-cols-2">
                            <Field label="Title" htmlFor="title" error={errors.title} className="sm:col-span-2">
                                <Input
                                    id="title"
                                    name="title"
                                    required
                                    maxLength={255}
                                    value={title}
                                    onChange={(event) => {
                                        setTitle(event.target.value);
                                        if (!slugTouched) setSlug(slugify(event.target.value));
                                    }}
                                />
                            </Field>
                            <Field
                                label="URL slug"
                                htmlFor="slug"
                                error={errors.slug}
                                hint={slug ? `/courses/${slug}` : 'Generated from the title.'}
                            >
                                <Input
                                    id="slug"
                                    name="slug"
                                    value={slug}
                                    pattern="[a-z0-9]+(-[a-z0-9]+)*"
                                    onChange={(event) => {
                                        setSlugTouched(true);
                                        setSlug(event.target.value);
                                    }}
                                />
                            </Field>
                            <Field
                                label="Short name"
                                htmlFor="short_name"
                                error={errors.short_name}
                                hint="Optional code, e.g. CYBER-101."
                            >
                                <Input
                                    id="short_name"
                                    name="short_name"
                                    defaultValue={course?.short_name ?? ''}
                                    maxLength={100}
                                />
                            </Field>
                            <Field
                                label="Subtitle"
                                htmlFor="subtitle"
                                error={errors.subtitle}
                                className="sm:col-span-2"
                            >
                                <Input
                                    id="subtitle"
                                    name="subtitle"
                                    defaultValue={course?.subtitle ?? ''}
                                    maxLength={255}
                                />
                            </Field>
                            <Field
                                label="Description"
                                htmlFor="description"
                                error={errors.description}
                                className="sm:col-span-2"
                            >
                                <Textarea
                                    id="description"
                                    name="description"
                                    rows={6}
                                    defaultValue={course?.description ?? ''}
                                />
                            </Field>
                            <Field
                                label="Thumbnail URL"
                                htmlFor="thumbnail_url"
                                error={errors.thumbnail_url}
                                className="sm:col-span-2"
                            >
                                <Input
                                    id="thumbnail_url"
                                    name="thumbnail_url"
                                    type="url"
                                    defaultValue={course?.thumbnail_url ?? ''}
                                />
                            </Field>
                        </CardContent>
                    </Card>

                    <Card>
                        <CardHeader>
                            <CardTitle>Ownership & format</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-4 sm:grid-cols-2">
                            <Field label="Organisation" htmlFor="organization_id" error={errors.organization_id}>
                                <Select
                                    id="organization_id"
                                    name="organization_id"
                                    value={organizationId}
                                    onChange={(event) => setOrganizationId(event.target.value)}
                                >
                                    <option value="">Personal (no organisation)</option>
                                    {organizations.map((organization) => (
                                        <option key={organization.id} value={organization.id}>
                                            {organization.name}
                                        </option>
                                    ))}
                                </Select>
                            </Field>
                            <Field label="Category" htmlFor="category_id" error={errors.category_id}>
                                <Select id="category_id" name="category_id" defaultValue={course?.category_id ?? ''}>
                                    <option value="">Uncategorised</option>
                                    {visibleCategories.map((category) => (
                                        <option key={category.id} value={category.id}>
                                            {category.name}
                                        </option>
                                    ))}
                                </Select>
                            </Field>
                            <Field label="Visibility" htmlFor="visibility" error={errors.visibility}>
                                <Select id="visibility" name="visibility" defaultValue={course?.visibility ?? 'public'}>
                                    <option value="public">Public — listed in the catalogue</option>
                                    <option value="organization">Organisation members only</option>
                                    <option value="hidden">Hidden — enrol by link or manually</option>
                                </Select>
                            </Field>
                            <Field label="Format" htmlFor="format" error={errors.format}>
                                <Select id="format" name="format" defaultValue={course?.format ?? 'topics'}>
                                    <option value="topics">Topics</option>
                                    <option value="weekly">Weekly</option>
                                    <option value="single_activity">Single activity</option>
                                </Select>
                            </Field>
                            <Field label="Level" htmlFor="level" error={errors.level}>
                                <Select id="level" name="level" defaultValue={course?.level ?? 'Beginner'}>
                                    {levels.map((level) => (
                                        <option key={level}>{level}</option>
                                    ))}
                                </Select>
                            </Field>
                            <div className="grid grid-cols-[1fr_7rem] gap-2">
                                <Field label="Price" htmlFor="price" error={errors.price} hint="Leave blank for free.">
                                    <Input
                                        id="price"
                                        name="price"
                                        inputMode="decimal"
                                        defaultValue={
                                            course && course.price_cents > 0
                                                ? (course.price_cents / 100).toFixed(2)
                                                : ''
                                        }
                                        placeholder="0.00"
                                    />
                                </Field>
                                <Field label="Currency" htmlFor="currency" error={errors.currency}>
                                    <Select id="currency" name="currency" defaultValue={course?.currency ?? 'usd'}>
                                        {currencies.map((currency) => (
                                            <option key={currency} value={currency}>
                                                {currency.toUpperCase()}
                                            </option>
                                        ))}
                                    </Select>
                                </Field>
                            </div>
                        </CardContent>
                    </Card>

                    <Card>
                        <CardHeader>
                            <CardTitle>Enrolment & completion</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-4 sm:grid-cols-2">
                            <Field label="Start date" htmlFor="starts_on" error={errors.starts_on}>
                                <Input
                                    id="starts_on"
                                    name="starts_on"
                                    type="date"
                                    defaultValue={dateOnly(course?.starts_at)}
                                />
                            </Field>
                            <Field label="End date" htmlFor="ends_on" error={errors.ends_on}>
                                <Input
                                    id="ends_on"
                                    name="ends_on"
                                    type="date"
                                    defaultValue={dateOnly(course?.ends_at)}
                                />
                            </Field>
                            <Field
                                label="Enrolment key"
                                htmlFor="enrollment_key"
                                error={errors.enrollment_key}
                                hint="Learners must enter this key to self-enrol. Leave blank for open enrolment."
                            >
                                <Input
                                    id="enrollment_key"
                                    name="enrollment_key"
                                    defaultValue={enrollmentKey ?? ''}
                                    autoComplete="off"
                                />
                            </Field>
                            <div className="grid content-start gap-3 pt-6">
                                <Checkbox
                                    name="self_enrollment"
                                    value="1"
                                    defaultChecked={course?.self_enrollment ?? true}
                                    label="Allow self enrolment"
                                />
                                <Checkbox
                                    name="certificates_enabled"
                                    value="1"
                                    defaultChecked={course?.certificates_enabled ?? true}
                                    label="Issue certificates on completion"
                                />
                                <Checkbox
                                    name="completion_tracking"
                                    value="1"
                                    defaultChecked={course?.completion_tracking ?? true}
                                    label="Track lesson completion"
                                />
                            </div>
                        </CardContent>
                    </Card>

                    <div className="flex justify-end">
                        <Button type="submit" disabled={processing}>
                            {processing ? 'Saving…' : submitLabel}
                        </Button>
                    </div>
                </>
            )}
        </Form>
    );
}
