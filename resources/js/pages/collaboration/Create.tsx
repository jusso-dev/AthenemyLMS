import { Form, Link } from '@inertiajs/react';
import { ArrowLeft } from 'lucide-react';
import { useState } from 'react';

import { ActivityIcon } from '@/components/course_structure/activity-icon';
import { Button } from '@/components/ui/button';
import { Field, Input, InputError, Select, Textarea } from '@/components/ui/form';
import { PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

interface Props {
    course: { id: number; title: string; slug: string };
    kinds: { kind: string; label: string; description: string; icon: string }[];
    sections: { id: number; title: string }[];
    selected_kind: string | null;
    selected_section: number | null;
}

export default function Create({ course, kinds, sections, selected_kind, selected_section }: Props) {
    const [kind, setKind] = useState(selected_kind ?? kinds[0]?.kind ?? 'glossary');

    return (
        <AppLayout title={`Add a collaborative activity — ${course.title}`}>
            <div className="mb-4">
                <Link
                    href={`/dashboard/courses/${course.slug}/curriculum`}
                    className="inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
                >
                    <ArrowLeft className="h-4 w-4" aria-hidden="true" /> {course.title}
                </Link>
            </div>
            <PageHeader
                title="Add a collaborative activity"
                description="Pick a type, name it, and choose where it goes."
            />
            {sections.length === 0 ? (
                <p className="text-sm text-muted-foreground">Add a section to the curriculum first.</p>
            ) : (
                <Form
                    action={`/dashboard/courses/${course.slug}/collaboration`}
                    method="post"
                    className="grid max-w-3xl gap-6"
                >
                    {({ errors, processing }) => (
                        <>
                            <fieldset>
                                <legend className="mb-2 text-sm font-medium">Activity type</legend>
                                <div className="grid gap-2 sm:grid-cols-2">
                                    {kinds.map((entry) => (
                                        <label
                                            key={entry.kind}
                                            className="flex cursor-pointer items-start gap-3 rounded-md border bg-card p-3 has-[:checked]:border-gold has-[:checked]:bg-accent"
                                        >
                                            <input
                                                type="radio"
                                                name="kind"
                                                value={entry.kind}
                                                checked={kind === entry.kind}
                                                onChange={() => setKind(entry.kind)}
                                                className="mt-1"
                                            />
                                            <span className="mt-0.5 rounded-md bg-primary/10 p-2 text-primary">
                                                <ActivityIcon name={entry.icon} className="h-4 w-4" />
                                            </span>
                                            <span>
                                                <span className="block text-sm font-medium">{entry.label}</span>
                                                <span className="block text-xs text-muted-foreground">
                                                    {entry.description}
                                                </span>
                                            </span>
                                        </label>
                                    ))}
                                </div>
                                <InputError message={errors.kind} />
                            </fieldset>
                            <Field label="Title" htmlFor="title" error={errors.title}>
                                <Input id="title" name="title" required />
                            </Field>
                            <Field label="Section" htmlFor="section_id" error={errors.section_id}>
                                <Select
                                    id="section_id"
                                    name="section_id"
                                    defaultValue={selected_section ?? sections[0]?.id}
                                >
                                    {sections.map((section) => (
                                        <option key={section.id} value={section.id}>
                                            {section.title}
                                        </option>
                                    ))}
                                </Select>
                            </Field>
                            <Field label="Introduction (Markdown)" htmlFor="intro" error={errors.intro}>
                                <Textarea id="intro" name="intro" rows={4} />
                            </Field>
                            <div>
                                <Button type="submit" disabled={processing}>
                                    Create activity
                                </Button>
                            </div>
                        </>
                    )}
                </Form>
            )}
        </AppLayout>
    );
}
