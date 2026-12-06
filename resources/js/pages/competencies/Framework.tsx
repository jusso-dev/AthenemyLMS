import { Form, router } from '@inertiajs/react';
import { Download, Pencil, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input, Select, Textarea } from '@/components/ui/form';
import { EmptyState, PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

interface Node {
    id: number;
    parent_id: number | null;
    short_name: string;
    id_number: string;
    description: string | null;
    complete_when_children_proficient: boolean;
    depth: number;
}

interface Props {
    organization: { id: number; name: string };
    framework: { id: number; name: string; id_number: string; description: string | null };
    competencies: Node[];
    scale: { name: string; default_rating: number };
    levels: { value: number; name: string; proficient: boolean }[];
}

function CompetencyFields({
    node,
    nodes,
    prefix,
    errors,
}: {
    node?: Node;
    nodes: Node[];
    prefix: string;
    errors: Record<string, string>;
}) {
    return (
        <>
            <Field label="Short name" htmlFor={`${prefix}-name`} error={errors.short_name}>
                <Input
                    id={`${prefix}-name`}
                    name="short_name"
                    defaultValue={node?.short_name}
                    required
                    maxLength={255}
                />
            </Field>
            <Field label="ID number" htmlFor={`${prefix}-id`} error={errors.id_number}>
                <Input id={`${prefix}-id`} name="id_number" defaultValue={node?.id_number} required maxLength={100} />
            </Field>
            <Field label="Parent" htmlFor={`${prefix}-parent`} error={errors.parent_id}>
                <Select id={`${prefix}-parent`} name="parent_id" defaultValue={node?.parent_id ?? ''}>
                    <option value="">Top level</option>
                    {nodes
                        .filter((candidate) => candidate.id !== node?.id)
                        .map((candidate) => (
                            <option key={candidate.id} value={candidate.id}>
                                {'— '.repeat(candidate.depth)}
                                {candidate.id_number} {candidate.short_name}
                            </option>
                        ))}
                </Select>
            </Field>
            <Field
                label="Description"
                htmlFor={`${prefix}-description`}
                error={errors.description}
                className="md:col-span-2"
            >
                <Textarea
                    id={`${prefix}-description`}
                    name="description"
                    defaultValue={node?.description ?? ''}
                    rows={2}
                />
            </Field>
            <div className="md:col-span-2">
                <Checkbox
                    name="complete_when_children_proficient"
                    value="1"
                    defaultChecked={node?.complete_when_children_proficient}
                    label="Mark proficient automatically when every child competency is proficient"
                />
            </div>
        </>
    );
}

export default function Framework({ organization, framework, competencies, scale, levels }: Props) {
    const [editing, setEditing] = useState<number | null>(null);
    const base = `/dashboard/competencies/${framework.id}`;

    return (
        <AppLayout title={`${framework.name} · Competencies`}>
            <PageHeader
                eyebrow={organization.name}
                title={framework.name}
                description={framework.description ?? undefined}
                actions={
                    <>
                        <a
                            href={`${base}/export`}
                            className="inline-flex h-9 items-center gap-2 rounded-md border px-3 text-sm font-medium hover:bg-muted"
                        >
                            <Download className="h-4 w-4" aria-hidden="true" /> Export CSV
                        </a>
                        <Button
                            variant="outline"
                            onClick={() => {
                                if (
                                    confirm(
                                        `Delete ${framework.name} and all its competencies, ratings and course links?`,
                                    )
                                )
                                    router.delete(base);
                            }}
                        >
                            <Trash2 className="h-4 w-4" aria-hidden="true" /> Delete
                        </Button>
                    </>
                }
            />

            <Card className="mb-6">
                <CardHeader>
                    <CardTitle>Scale: {scale.name}</CardTitle>
                </CardHeader>
                <CardContent className="flex flex-wrap gap-2">
                    {levels.map((level) => (
                        <Badge key={level.value} variant={level.proficient ? 'success' : 'secondary'}>
                            {level.value}. {level.name}
                            {level.proficient ? ' · proficient' : ''}
                            {level.value === scale.default_rating ? ' · default' : ''}
                        </Badge>
                    ))}
                </CardContent>
            </Card>

            <Card className="mb-6">
                <CardHeader>
                    <CardTitle>Competencies</CardTitle>
                    <CardDescription>{framework.id_number}</CardDescription>
                </CardHeader>
                <CardContent>
                    {competencies.length === 0 ? (
                        <EmptyState title="No competencies yet" description="Add the first one below." />
                    ) : (
                        <ul className="divide-y rounded-md border" aria-label="Competency tree">
                            {competencies.map((node) => (
                                <li key={node.id} className="px-3 py-2">
                                    <div
                                        className="flex items-start justify-between gap-2"
                                        style={{ paddingLeft: `${node.depth * 1.5}rem` }}
                                    >
                                        <div className="min-w-0">
                                            <span className="mr-2 font-mono text-xs text-muted-foreground">
                                                {node.id_number}
                                            </span>
                                            <span className="font-medium">{node.short_name}</span>
                                            {node.complete_when_children_proficient ? (
                                                <Badge variant="outline" className="ml-2">
                                                    Completes with children
                                                </Badge>
                                            ) : null}
                                            {node.description ? (
                                                <p className="text-xs text-muted-foreground">{node.description}</p>
                                            ) : null}
                                        </div>
                                        <div className="flex shrink-0 gap-1">
                                            <Button
                                                variant="ghost"
                                                size="icon"
                                                aria-label={`Edit ${node.short_name}`}
                                                onClick={() => setEditing(editing === node.id ? null : node.id)}
                                            >
                                                <Pencil className="h-4 w-4" />
                                            </Button>
                                            <Button
                                                variant="ghost"
                                                size="icon"
                                                aria-label={`Delete ${node.short_name}`}
                                                onClick={() => {
                                                    if (confirm(`Delete ${node.short_name} and its children?`))
                                                        router.delete(`${base}/competencies/${node.id}`, {
                                                            preserveScroll: true,
                                                        });
                                                }}
                                            >
                                                <Trash2 className="h-4 w-4" />
                                            </Button>
                                        </div>
                                    </div>
                                    {editing === node.id ? (
                                        <Form
                                            action={`${base}/competencies/${node.id}`}
                                            method="put"
                                            options={{ preserveScroll: true }}
                                            onSuccess={() => setEditing(null)}
                                            className="mt-3 grid gap-3 md:grid-cols-3"
                                        >
                                            {({ errors, processing }) => (
                                                <>
                                                    <CompetencyFields
                                                        node={node}
                                                        nodes={competencies}
                                                        prefix={`edit-${node.id}`}
                                                        errors={errors}
                                                    />
                                                    <div className="md:col-span-3">
                                                        <Button type="submit" size="sm" disabled={processing}>
                                                            Save
                                                        </Button>
                                                    </div>
                                                </>
                                            )}
                                        </Form>
                                    ) : null}
                                </li>
                            ))}
                        </ul>
                    )}
                </CardContent>
            </Card>

            <Card>
                <CardHeader>
                    <CardTitle>Add competency</CardTitle>
                </CardHeader>
                <CardContent>
                    <Form
                        action={`${base}/competencies`}
                        method="post"
                        options={{ preserveScroll: true }}
                        resetOnSuccess
                        className="grid gap-3 md:grid-cols-3"
                    >
                        {({ errors, processing }) => (
                            <>
                                <CompetencyFields nodes={competencies} prefix="new" errors={errors} />
                                <div className="md:col-span-3">
                                    <Button type="submit" disabled={processing}>
                                        Add competency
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
