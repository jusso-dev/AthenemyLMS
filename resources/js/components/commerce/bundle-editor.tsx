import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { Button } from '@/components/ui/button';
import { Checkbox, Field, Input, InputError, Select, Textarea } from '@/components/ui/form';

export interface Bundle {
    id: number;
    title: string;
    slug: string;
    description: string | null;
    price_cents: number;
    currency: string;
    status: 'draft' | 'published' | 'archived';
    course_ids: number[];
}

export interface CourseOption {
    id: number;
    title: string;
    price_cents: number;
    currency: string;
}

export function BundleEditor({
    organizationId,
    courses,
    bundle,
    onDone,
}: {
    organizationId: number;
    courses: CourseOption[];
    bundle?: Bundle;
    onDone: () => void;
}) {
    const form = useForm({
        organization_id: organizationId,
        title: bundle?.title ?? '',
        slug: bundle?.slug ?? '',
        description: bundle?.description ?? '',
        price: bundle ? (bundle.price_cents / 100).toFixed(2) : '',
        currency: bundle?.currency ?? 'usd',
        status: bundle?.status ?? 'draft',
        course_ids: bundle?.course_ids ?? ([] as number[]),
    });
    const id = bundle ? `bundle-${bundle.id}` : 'bundle-new';
    const listPrice = courses
        .filter((course) => form.data.course_ids.includes(course.id))
        .reduce((sum, course) => sum + course.price_cents, 0);

    function toggle(courseId: number, checked: boolean) {
        form.setData(
            'course_ids',
            checked ? [...form.data.course_ids, courseId] : form.data.course_ids.filter((id) => id !== courseId),
        );
    }

    function submit(event: FormEvent) {
        event.preventDefault();
        const options = { preserveScroll: true, onSuccess: onDone };
        if (bundle) form.put(`/dashboard/commerce/bundles/${bundle.id}`, options);
        else form.post('/dashboard/commerce/bundles', options);
    }

    return (
        <form
            onSubmit={submit}
            className="grid gap-4 rounded-lg border bg-muted/30 p-4 sm:grid-cols-2"
            aria-label={bundle ? `Edit bundle ${bundle.title}` : 'New bundle'}
        >
            <Field label="Title" htmlFor={`${id}-title`} error={form.errors.title}>
                <Input
                    id={`${id}-title`}
                    value={form.data.title}
                    onChange={(e) => form.setData('title', e.target.value)}
                    required
                />
            </Field>
            <Field
                label="URL slug"
                htmlFor={`${id}-slug`}
                error={form.errors.slug}
                hint="Generated from the title when empty."
            >
                <Input
                    id={`${id}-slug`}
                    value={form.data.slug}
                    onChange={(e) => form.setData('slug', e.target.value)}
                />
            </Field>
            <Field
                label="Description"
                htmlFor={`${id}-description`}
                error={form.errors.description}
                className="sm:col-span-2"
            >
                <Textarea
                    id={`${id}-description`}
                    value={form.data.description}
                    onChange={(e) => form.setData('description', e.target.value)}
                />
            </Field>
            <Field
                label="Price"
                htmlFor={`${id}-price`}
                error={form.errors.price}
                hint={listPrice > 0 ? `Courses individually: ${(listPrice / 100).toFixed(2)}` : undefined}
            >
                <Input
                    id={`${id}-price`}
                    type="number"
                    min={0}
                    step="0.01"
                    value={form.data.price}
                    onChange={(e) => form.setData('price', e.target.value)}
                    required
                />
            </Field>
            <Field label="Currency" htmlFor={`${id}-currency`} error={form.errors.currency}>
                <Input
                    id={`${id}-currency`}
                    maxLength={3}
                    value={form.data.currency}
                    onChange={(e) => form.setData('currency', e.target.value.toLowerCase())}
                />
            </Field>
            <Field label="Status" htmlFor={`${id}-status`} error={form.errors.status}>
                <Select
                    id={`${id}-status`}
                    value={form.data.status}
                    onChange={(e) => form.setData('status', e.target.value as Bundle['status'])}
                >
                    <option value="draft">Draft</option>
                    <option value="published">Published</option>
                    <option value="archived">Archived</option>
                </Select>
            </Field>
            <fieldset className="grid gap-2 sm:col-span-2">
                <legend className="mb-1 text-sm font-medium">Courses</legend>
                {courses.length === 0 ? (
                    <p className="text-sm text-muted-foreground">This organisation has no courses yet.</p>
                ) : null}
                <div className="grid gap-1.5 sm:grid-cols-2">
                    {courses.map((course) => (
                        <Checkbox
                            key={course.id}
                            label={course.title}
                            checked={form.data.course_ids.includes(course.id)}
                            onChange={(e) => toggle(course.id, e.target.checked)}
                        />
                    ))}
                </div>
                <InputError message={form.errors.course_ids} />
            </fieldset>
            <div className="flex gap-2 sm:col-span-2">
                <Button type="submit" disabled={form.processing}>
                    {bundle ? 'Save bundle' : 'Create bundle'}
                </Button>
                <Button variant="ghost" onClick={onDone}>
                    Cancel
                </Button>
            </div>
        </form>
    );
}
