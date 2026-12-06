import { Form, router } from '@inertiajs/react';
import { Plus, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { CourseTabs } from '@/components/assessments/course-tabs';
import { manageUrl, type CourseRef } from '@/components/assessments/types';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input, InputError, Select } from '@/components/ui/form';
import { EmptyState, PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

interface Scale {
    id: number;
    name: string;
    items: string[];
    shared: boolean;
}

interface Outcome {
    id: number;
    short_name: string;
    full_name: string;
    scale_id: number;
    scale: string[] | null;
    shared: boolean;
}

export default function Scales({
    course,
    scales,
    outcomes,
    can_share,
}: {
    course: CourseRef;
    scales: Scale[];
    outcomes: Outcome[];
    can_share: boolean;
}) {
    const [items, setItems] = useState(['Not yet', 'Achieved', 'Excellent']);

    return (
        <AppLayout title={`Scales · ${course.title}`}>
            <PageHeader
                eyebrow={course.title}
                title="Scales and outcomes"
                description="Grade with words instead of numbers, and track outcomes learners should show across activities."
            />
            <CourseTabs course={course} active="scales" />

            <div className="grid gap-6 lg:grid-cols-2">
                <Card>
                    <CardHeader>
                        <CardTitle>Scales</CardTitle>
                        <p className="text-sm text-muted-foreground">
                            Items run from lowest to highest. In the gradebook, the lowest counts as 0% and the highest
                            as 100%.
                        </p>
                    </CardHeader>
                    <CardContent className="grid gap-4">
                        {scales.length ? (
                            <ul className="grid gap-2">
                                {scales.map((scale) => (
                                    <li
                                        key={scale.id}
                                        className="flex items-start justify-between gap-2 rounded-md border px-3 py-2"
                                    >
                                        <div>
                                            <div className="font-medium">
                                                {scale.name}{' '}
                                                {scale.shared ? <Badge variant="outline">Shared</Badge> : null}
                                            </div>
                                            <div className="text-sm text-muted-foreground">
                                                {scale.items.join(' → ')}
                                            </div>
                                        </div>
                                        <Button
                                            variant="ghost"
                                            size="icon"
                                            aria-label={`Delete ${scale.name}`}
                                            onClick={() =>
                                                router.delete(manageUrl(course, `/grade-scales/${scale.id}`), {
                                                    preserveScroll: true,
                                                })
                                            }
                                        >
                                            <Trash2 className="h-4 w-4" />
                                        </Button>
                                    </li>
                                ))}
                            </ul>
                        ) : (
                            <EmptyState title="No scales yet" description="Create one to grade with words." />
                        )}
                        <Form
                            action={manageUrl(course, '/grade-scales')}
                            method="post"
                            transform={(data) => ({ ...data, items, shared: data.shared === 'on' })}
                            options={{ preserveScroll: true }}
                            resetOnSuccess
                            className="grid gap-3 border-t pt-4"
                            aria-label="New scale"
                        >
                            {({ errors, processing }) => (
                                <>
                                    <Field label="Scale name" htmlFor="scale-name" error={errors.name}>
                                        <Input id="scale-name" name="name" required />
                                    </Field>
                                    <fieldset className="grid gap-2">
                                        <legend className="mb-1 text-sm font-medium">Items, lowest first</legend>
                                        {items.map((item, index) => (
                                            <div key={index} className="flex gap-2">
                                                <Input
                                                    aria-label={`Scale item ${index + 1}`}
                                                    value={item}
                                                    onChange={(e) =>
                                                        setItems(
                                                            items.map((it, i) => (i === index ? e.target.value : it)),
                                                        )
                                                    }
                                                />
                                                <Button
                                                    variant="ghost"
                                                    size="icon"
                                                    aria-label={`Remove item ${index + 1}`}
                                                    disabled={items.length <= 2}
                                                    onClick={() => setItems(items.filter((_, i) => i !== index))}
                                                >
                                                    <Trash2 className="h-4 w-4" />
                                                </Button>
                                            </div>
                                        ))}
                                        <div>
                                            <Button
                                                variant="outline"
                                                size="sm"
                                                onClick={() => setItems([...items, ''])}
                                            >
                                                <Plus className="h-4 w-4" /> Add item
                                            </Button>
                                        </div>
                                        <InputError message={errors.items} />
                                    </fieldset>
                                    {can_share ? (
                                        <Checkbox name="shared" label="Share with the whole organisation" />
                                    ) : null}
                                    <div>
                                        <Button type="submit" disabled={processing}>
                                            Create scale
                                        </Button>
                                    </div>
                                </>
                            )}
                        </Form>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>Outcomes</CardTitle>
                        <p className="text-sm text-muted-foreground">
                            Link outcomes to assessments in each assessment's page, then rate learners against them.
                        </p>
                    </CardHeader>
                    <CardContent className="grid gap-4">
                        {outcomes.length ? (
                            <ul className="grid gap-2">
                                {outcomes.map((outcome) => (
                                    <li
                                        key={outcome.id}
                                        className="flex items-start justify-between gap-2 rounded-md border px-3 py-2"
                                    >
                                        <div>
                                            <div className="font-medium">
                                                {outcome.short_name}{' '}
                                                {outcome.shared ? <Badge variant="outline">Shared</Badge> : null}
                                            </div>
                                            <div className="text-sm">{outcome.full_name}</div>
                                            <div className="text-xs text-muted-foreground">
                                                {outcome.scale?.join(' → ')}
                                            </div>
                                        </div>
                                        <Button
                                            variant="ghost"
                                            size="icon"
                                            aria-label={`Delete ${outcome.short_name}`}
                                            onClick={() =>
                                                router.delete(manageUrl(course, `/grade-outcomes/${outcome.id}`), {
                                                    preserveScroll: true,
                                                })
                                            }
                                        >
                                            <Trash2 className="h-4 w-4" />
                                        </Button>
                                    </li>
                                ))}
                            </ul>
                        ) : (
                            <EmptyState title="No outcomes yet" description="Outcomes need a scale to be graded on." />
                        )}
                        <Form
                            action={manageUrl(course, '/grade-outcomes')}
                            method="post"
                            transform={(data) => ({
                                ...data,
                                scale_id: Number(data.scale_id),
                                shared: data.shared === 'on',
                            })}
                            options={{ preserveScroll: true }}
                            resetOnSuccess
                            className="grid gap-3 border-t pt-4"
                            aria-label="New outcome"
                        >
                            {({ errors, processing }) => (
                                <>
                                    <Field label="Short name" htmlFor="outcome-short" error={errors.short_name}>
                                        <Input id="outcome-short" name="short_name" required />
                                    </Field>
                                    <Field label="Full description" htmlFor="outcome-full" error={errors.full_name}>
                                        <Input id="outcome-full" name="full_name" required />
                                    </Field>
                                    <Field label="Scale" htmlFor="outcome-scale" error={errors.scale_id}>
                                        <Select id="outcome-scale" name="scale_id" required>
                                            <option value="">Choose…</option>
                                            {scales.map((scale) => (
                                                <option key={scale.id} value={scale.id}>
                                                    {scale.name}
                                                </option>
                                            ))}
                                        </Select>
                                    </Field>
                                    {can_share ? (
                                        <Checkbox name="shared" label="Share with the whole organisation" />
                                    ) : null}
                                    <div>
                                        <Button type="submit" disabled={processing || !scales.length}>
                                            Create outcome
                                        </Button>
                                    </div>
                                </>
                            )}
                        </Form>
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
