import { Form, Link } from '@inertiajs/react';
import { ListChecks } from 'lucide-react';

import { PlanStatusBadge } from '@/components/badges/badge-medal';
import { CompetencyPicker, toIso } from '@/components/badges/competency-picker';
import type { Choice, PlanStatus } from '@/components/badges/types';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, Textarea } from '@/components/ui/form';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDate } from '@/lib/utils';

interface Template {
    id: number;
    name: string;
    description: string | null;
    due_at: string | null;
    competencies: number;
    plans: number;
    complete: number;
}

interface Review {
    id: number;
    name: string;
    status: PlanStatus;
    learner: string;
    review_requested_at: string | null;
    due_at: string | null;
}

interface Props {
    organization: { id: number; name: string };
    templates: Template[];
    competencies: Choice[];
    reviews: Review[];
}

export default function Templates({ organization, templates, competencies, reviews }: Props) {
    return (
        <AppLayout title="Learning plans">
            <PageHeader
                eyebrow={organization.name}
                title="Learning plans"
                description="Templates bundle competencies with a due date; assign them to people or whole cohorts."
                actions={
                    <LinkButton href="/dashboard/competencies" variant="outline">
                        Competency frameworks
                    </LinkButton>
                }
            />

            {reviews.length > 0 ? (
                <Card className="mb-6">
                    <CardHeader>
                        <CardTitle>Waiting for review</CardTitle>
                        <CardDescription>
                            Plans learners asked you to review, and drafts not yet started.
                        </CardDescription>
                    </CardHeader>
                    <CardContent>
                        <ul className="divide-y rounded-md border">
                            {reviews.map((plan) => (
                                <li key={plan.id} className="flex flex-wrap items-center gap-3 px-3 py-2 text-sm">
                                    <Link
                                        href={`/dashboard/learning-plans/${plan.id}`}
                                        className="font-medium hover:underline"
                                    >
                                        {plan.name}
                                    </Link>
                                    <span className="text-muted-foreground">{plan.learner}</span>
                                    <PlanStatusBadge status={plan.status} />
                                    {plan.review_requested_at ? (
                                        <span className="ml-auto text-xs text-muted-foreground">
                                            Requested {formatDate(plan.review_requested_at)}
                                        </span>
                                    ) : null}
                                </li>
                            ))}
                        </ul>
                    </CardContent>
                </Card>
            ) : null}

            <Card className="mb-6">
                <CardHeader>
                    <CardTitle>Templates</CardTitle>
                </CardHeader>
                <CardContent>
                    {templates.length === 0 ? (
                        <EmptyState
                            icon={<ListChecks className="h-8 w-8" />}
                            title="No plan templates yet"
                            description="Create one below from your competency frameworks."
                        />
                    ) : (
                        <Table>
                            <thead>
                                <tr>
                                    <Th>Template</Th>
                                    <Th>Due</Th>
                                    <Th className="text-right">Competencies</Th>
                                    <Th className="text-right">Plans</Th>
                                    <Th className="text-right">Complete</Th>
                                </tr>
                            </thead>
                            <tbody>
                                {templates.map((template) => (
                                    <tr key={template.id}>
                                        <Td>
                                            <Link
                                                href={`/dashboard/learning-plans/templates/${template.id}`}
                                                className="font-medium hover:underline"
                                            >
                                                {template.name}
                                            </Link>
                                        </Td>
                                        <Td>{formatDate(template.due_at)}</Td>
                                        <Td className="text-right tabular-nums">{template.competencies}</Td>
                                        <Td className="text-right tabular-nums">{template.plans}</Td>
                                        <Td className="text-right tabular-nums">{template.complete}</Td>
                                    </tr>
                                ))}
                            </tbody>
                        </Table>
                    )}
                </CardContent>
            </Card>

            <Card>
                <CardHeader>
                    <CardTitle>New template</CardTitle>
                </CardHeader>
                <CardContent>
                    <Form
                        action={`/dashboard/learning-plans/templates?organization=${organization.id}`}
                        method="post"
                        transform={(data) => ({ ...data, due_at: toIso(data.due_at as FormDataEntryValue | null) })}
                        className="grid gap-3"
                    >
                        {({ errors, processing }) => (
                            <>
                                <div className="grid gap-3 md:grid-cols-2">
                                    <Field label="Name" htmlFor="template-name" error={errors.name}>
                                        <Input id="template-name" name="name" required maxLength={255} />
                                    </Field>
                                    <Field label="Due" htmlFor="template-due" error={errors.due_at}>
                                        <Input id="template-due" name="due_at" type="datetime-local" />
                                    </Field>
                                </div>
                                <Field label="Description" htmlFor="template-description" error={errors.description}>
                                    <Textarea id="template-description" name="description" rows={2} />
                                </Field>
                                <CompetencyPicker choices={competencies} />
                                {errors.competency_ids ? (
                                    <p className="text-sm text-destructive" role="alert">
                                        {errors.competency_ids}
                                    </p>
                                ) : null}
                                <div>
                                    <Button type="submit" disabled={processing}>
                                        Create template
                                    </Button>
                                </div>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>
        </AppLayout>
    );
}
