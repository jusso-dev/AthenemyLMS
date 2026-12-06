import { Form, Link } from '@inertiajs/react';
import { BookOpen, Clock, LibraryBig, ListChecks, Search } from 'lucide-react';
import { useState } from 'react';

import type { OrganizationOption } from '@/components/authoring/types';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input, InputError, Select } from '@/components/ui/form';
import { EmptyState, PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { cn } from '@/lib/utils';

interface Template {
    id: string;
    category: string;
    title: string;
    summary: string;
    lessons: { title: string; minutes: number }[];
    assessment: { prompt: string }[] | null;
    suggested_duration_minutes: number;
    version: number;
    tags: string[];
    required_suggestion: boolean;
}

interface Props {
    templates: { template: Template; adopted_course_slugs: string[] }[];
    categories: string[];
    organizations: OrganizationOption[];
    filters: { q: string; category: string | null };
}

export default function Library({ templates, categories, organizations, filters }: Props) {
    const [open, setOpen] = useState<string | null>(null);

    return (
        <AppLayout title="Course library">
            <PageHeader
                eyebrow="Teach"
                title="Course library"
                description="Editable starter courses. Using a template creates a draft copy you own — customise placeholders before publishing."
            />

            <div className="mb-6 flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
                <nav aria-label="Template categories" className="flex flex-wrap gap-1">
                    {[null, ...categories].map((category) => {
                        const active = (filters.category ?? null) === category;
                        const params = new URLSearchParams();
                        if (category) params.set('category', category);
                        if (filters.q) params.set('q', filters.q);
                        return (
                            <Link
                                key={category ?? 'all'}
                                href={`/dashboard/library${params.toString() ? `?${params}` : ''}`}
                                preserveState
                                aria-current={active ? 'page' : undefined}
                                className={cn(
                                    'rounded-md px-3 py-1.5 text-sm font-medium text-muted-foreground hover:bg-muted hover:text-foreground',
                                    active && 'bg-navy text-white hover:bg-navy hover:text-white',
                                )}
                            >
                                {category ?? 'All'}
                            </Link>
                        );
                    })}
                </nav>
                <Form
                    action="/dashboard/library"
                    method="get"
                    className="relative w-full sm:max-w-xs"
                    options={{ preserveState: true }}
                >
                    <Search
                        className="pointer-events-none absolute top-3 left-3 h-4 w-4 text-muted-foreground"
                        aria-hidden="true"
                    />
                    {filters.category ? <input type="hidden" name="category" value={filters.category} /> : null}
                    <Input
                        type="search"
                        name="q"
                        defaultValue={filters.q}
                        placeholder="Search templates"
                        aria-label="Search templates"
                        className="pl-9"
                    />
                </Form>
            </div>

            {templates.length === 0 ? (
                <EmptyState
                    icon={<LibraryBig className="h-8 w-8" />}
                    title="No templates found"
                    description="Try another search or category."
                />
            ) : (
                <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
                    {templates.map(({ template, adopted_course_slugs }) => (
                        <Card key={template.id} className="flex flex-col">
                            <CardHeader>
                                <div className="flex flex-wrap items-center gap-2">
                                    <Badge variant="gold">{template.category}</Badge>
                                    <span className="text-xs text-muted-foreground">v{template.version}</span>
                                </div>
                                <CardTitle>{template.title}</CardTitle>
                                <CardDescription>{template.summary}</CardDescription>
                            </CardHeader>
                            <CardContent className="grid flex-1 content-start gap-3 text-sm">
                                <div className="flex flex-wrap gap-4 text-muted-foreground">
                                    <span className="inline-flex items-center gap-1">
                                        <BookOpen className="h-4 w-4" aria-hidden="true" /> {template.lessons.length}{' '}
                                        lessons
                                    </span>
                                    <span className="inline-flex items-center gap-1">
                                        <Clock className="h-4 w-4" aria-hidden="true" />{' '}
                                        {template.suggested_duration_minutes} min
                                    </span>
                                    {template.assessment?.length ? (
                                        <span className="inline-flex items-center gap-1">
                                            <ListChecks className="h-4 w-4" aria-hidden="true" />{' '}
                                            {template.assessment.length}-question check
                                        </span>
                                    ) : null}
                                </div>
                                <details>
                                    <summary className="cursor-pointer text-primary hover:underline">
                                        Preview outline
                                    </summary>
                                    <ol className="mt-2 list-decimal pl-5 text-muted-foreground">
                                        {template.lessons.map((lesson) => (
                                            <li key={lesson.title}>
                                                {lesson.title} <span className="text-xs">({lesson.minutes} min)</span>
                                            </li>
                                        ))}
                                    </ol>
                                </details>
                                {adopted_course_slugs.length > 0 ? (
                                    <p className="text-xs text-muted-foreground">
                                        You already have a copy:{' '}
                                        {adopted_course_slugs.map((slug, index) => (
                                            <span key={slug}>
                                                {index > 0 ? ', ' : ''}
                                                <Link
                                                    href={`/dashboard/courses/${slug}/edit`}
                                                    className="text-primary hover:underline"
                                                >
                                                    {slug}
                                                </Link>
                                            </span>
                                        ))}
                                    </p>
                                ) : null}
                            </CardContent>
                            <CardFooter className="flex-col items-stretch">
                                {open === template.id ? (
                                    <Form
                                        action={`/dashboard/library/${template.id}/adoptions`}
                                        method="post"
                                        className="grid gap-3"
                                        errorBag={`adopt-${template.id}`}
                                    >
                                        {({ errors, processing }) => (
                                            <>
                                                <input type="hidden" name="_form" value={`adopt-${template.id}`} />
                                                <Field
                                                    label="Create for"
                                                    htmlFor={`org-${template.id}`}
                                                    error={errors.organization_id}
                                                >
                                                    <Select
                                                        id={`org-${template.id}`}
                                                        name="organization_id"
                                                        defaultValue={organizations[0]?.id ?? ''}
                                                    >
                                                        <option value="">Personal (no organisation)</option>
                                                        {organizations.map((organization) => (
                                                            <option key={organization.id} value={organization.id}>
                                                                {organization.name}
                                                            </option>
                                                        ))}
                                                    </Select>
                                                </Field>
                                                {organizations.length > 0 ? (
                                                    <div className="grid gap-2">
                                                        <Checkbox
                                                            name="required"
                                                            value="1"
                                                            defaultChecked={template.required_suggestion}
                                                            label="Required for organisation members"
                                                        />
                                                        <Checkbox
                                                            name="auto_enroll_future_members"
                                                            value="1"
                                                            label="Auto-enrol members who join later"
                                                        />
                                                    </div>
                                                ) : null}
                                                <InputError
                                                    message={
                                                        errors.organization_id ? undefined : Object.values(errors)[0]
                                                    }
                                                />
                                                <div className="flex gap-2">
                                                    <Button type="submit" disabled={processing}>
                                                        {processing ? 'Creating…' : 'Create draft course'}
                                                    </Button>
                                                    <Button variant="ghost" onClick={() => setOpen(null)}>
                                                        Cancel
                                                    </Button>
                                                </div>
                                            </>
                                        )}
                                    </Form>
                                ) : (
                                    <Button variant="outline" onClick={() => setOpen(template.id)}>
                                        Use template
                                    </Button>
                                )}
                            </CardFooter>
                        </Card>
                    ))}
                </div>
            )}
        </AppLayout>
    );
}
