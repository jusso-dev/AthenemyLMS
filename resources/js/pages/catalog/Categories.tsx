import { Form, router } from '@inertiajs/react';
import { FolderTree, Pencil, Trash2, X } from 'lucide-react';
import { useState } from 'react';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, Label, Select, Textarea } from '@/components/ui/form';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

interface CategoryNode {
    id: number;
    organization_id: number | null;
    parent_id: number | null;
    name: string;
    slug: string;
    description: string | null;
    position: number;
    depth: number;
    path: string;
}

interface Props {
    categories: CategoryNode[];
    counts: { category_id: number; courses: number }[];
    scopes: { organization_id: number | null; label: string }[];
    organization_id: number | null;
    max_depth: number;
}

const GLOBAL = 'global';

export default function Categories({ categories, counts, scopes, organization_id, max_depth }: Props) {
    const [editing, setEditing] = useState<CategoryNode | null>(null);
    const courseCount = (id: number) => counts.find((count) => count.category_id === id)?.courses ?? 0;
    const scopeValue = organization_id === null ? GLOBAL : String(organization_id);
    const parents = categories.filter((category) => category.depth < max_depth);

    const switchScope = (value: string) =>
        router.get('/dashboard/courses/categories', value === GLOBAL ? {} : { organization_id: value });

    const remove = (category: CategoryNode) => {
        if (
            window.confirm(
                `Delete “${category.name}”? Its subcategories move up a level and its courses become uncategorised.`,
            )
        ) {
            router.delete(`/dashboard/courses/categories/${category.id}`, { preserveScroll: true });
        }
    };

    return (
        <AppLayout title="Course categories">
            <PageHeader
                eyebrow="Teach"
                title="Course categories"
                description="Group courses in the catalogue. Nest up to three levels; lower numbers sort first."
            />

            {scopes.length > 1 ? (
                <div className="mb-6 grid max-w-sm gap-1.5">
                    <Label htmlFor="scope">Categories for</Label>
                    <Select id="scope" value={scopeValue} onChange={(event) => switchScope(event.target.value)}>
                        {scopes.map((scope) => (
                            <option
                                key={scope.organization_id ?? GLOBAL}
                                value={scope.organization_id === null ? GLOBAL : scope.organization_id}
                            >
                                {scope.label}
                            </option>
                        ))}
                    </Select>
                </div>
            ) : null}

            <div className="grid gap-6 xl:grid-cols-[1fr_22rem]">
                <div>
                    {categories.length === 0 ? (
                        <EmptyState
                            icon={<FolderTree className="h-8 w-8" aria-hidden="true" />}
                            title="No categories yet"
                            description="Add a category to start organising the catalogue."
                        />
                    ) : (
                        <Table aria-label="Categories">
                            <thead>
                                <tr>
                                    <Th>Name</Th>
                                    <Th className="hidden sm:table-cell">Slug</Th>
                                    <Th className="text-right">Order</Th>
                                    <Th className="text-right">Courses</Th>
                                    <Th>
                                        <span className="sr-only">Actions</span>
                                    </Th>
                                </tr>
                            </thead>
                            <tbody>
                                {categories.map((category) => (
                                    <tr key={category.id}>
                                        <Td>
                                            <div
                                                className="flex items-center gap-2"
                                                style={{ paddingLeft: `${category.depth * 1.25}rem` }}
                                            >
                                                {category.depth > 0 ? (
                                                    <span aria-hidden="true" className="text-muted-foreground">
                                                        └
                                                    </span>
                                                ) : null}
                                                <span className="font-medium">{category.name}</span>
                                                <span className="sr-only">({category.path})</span>
                                            </div>
                                            {category.description ? (
                                                <p
                                                    className="mt-1 text-xs text-muted-foreground"
                                                    style={{ paddingLeft: `${category.depth * 1.25}rem` }}
                                                >
                                                    {category.description}
                                                </p>
                                            ) : null}
                                        </Td>
                                        <Td className="hidden font-mono text-xs text-muted-foreground sm:table-cell">
                                            {category.slug}
                                        </Td>
                                        <Td className="text-right tabular-nums">{category.position}</Td>
                                        <Td className="text-right">
                                            <Badge variant="outline">{courseCount(category.id)}</Badge>
                                        </Td>
                                        <Td>
                                            <div className="flex justify-end gap-1">
                                                <Button
                                                    size="sm"
                                                    variant="ghost"
                                                    aria-label={`Edit ${category.name}`}
                                                    onClick={() => setEditing(category)}
                                                >
                                                    <Pencil className="h-4 w-4" aria-hidden="true" />
                                                </Button>
                                                <Button
                                                    size="sm"
                                                    variant="ghost"
                                                    aria-label={`Delete ${category.name}`}
                                                    onClick={() => remove(category)}
                                                >
                                                    <Trash2 className="h-4 w-4" aria-hidden="true" />
                                                </Button>
                                            </div>
                                        </Td>
                                    </tr>
                                ))}
                            </tbody>
                        </Table>
                    )}
                </div>

                <Card className="content-start">
                    <CardHeader>
                        <CardTitle className="flex items-center justify-between text-base">
                            {editing ? `Edit ${editing.name}` : 'Add a category'}
                            {editing ? (
                                <Button
                                    size="sm"
                                    variant="ghost"
                                    aria-label="Cancel editing"
                                    onClick={() => setEditing(null)}
                                >
                                    <X className="h-4 w-4" aria-hidden="true" />
                                </Button>
                            ) : null}
                        </CardTitle>
                        <CardDescription>
                            {editing ? 'Change its name, parent, or order.' : 'Leave the slug blank to generate one.'}
                        </CardDescription>
                    </CardHeader>
                    <CardContent>
                        <CategoryForm
                            key={editing?.id ?? 'new'}
                            category={editing}
                            parents={parents.filter(
                                (parent) =>
                                    !editing ||
                                    !(parent.id === editing.id || parent.path.startsWith(`${editing.path} › `)),
                            )}
                            organizationId={organization_id}
                            onSaved={() => setEditing(null)}
                        />
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}

function CategoryForm({
    category,
    parents,
    organizationId,
    onSaved,
}: {
    category: CategoryNode | null;
    parents: CategoryNode[];
    organizationId: number | null;
    onSaved: () => void;
}) {
    return (
        <Form
            action={category ? `/dashboard/courses/categories/${category.id}` : '/dashboard/courses/categories'}
            method={category ? 'put' : 'post'}
            className="grid gap-4"
            options={{ preserveScroll: true }}
            resetOnSuccess={!category}
            onSuccess={onSaved}
        >
            {({ errors, processing }) => (
                <>
                    {organizationId !== null && !category ? (
                        <input type="hidden" name="organization_id" value={organizationId} />
                    ) : null}
                    <Field label="Name" htmlFor="category-name" error={errors.name}>
                        <Input id="category-name" name="name" defaultValue={category?.name} required maxLength={100} />
                    </Field>
                    <Field label="Slug" htmlFor="category-slug" error={errors.slug}>
                        <Input
                            id="category-slug"
                            name="slug"
                            defaultValue={category?.slug}
                            maxLength={120}
                            pattern="[a-z0-9]+(-[a-z0-9]+)*"
                        />
                    </Field>
                    <Field label="Parent category" htmlFor="category-parent" error={errors.parent_id}>
                        <Select id="category-parent" name="parent_id" defaultValue={category?.parent_id ?? ''}>
                            <option value="">None (top level)</option>
                            {parents.map((parent) => (
                                <option key={parent.id} value={parent.id}>
                                    {parent.path}
                                </option>
                            ))}
                        </Select>
                    </Field>
                    <Field
                        label="Order"
                        htmlFor="category-position"
                        error={errors.position}
                        hint="Lower numbers appear first among siblings."
                    >
                        <Input
                            id="category-position"
                            name="position"
                            type="number"
                            min={0}
                            max={10000}
                            defaultValue={category?.position}
                        />
                    </Field>
                    <Field label="Description" htmlFor="category-description" error={errors.description}>
                        <Textarea
                            id="category-description"
                            name="description"
                            rows={3}
                            maxLength={500}
                            defaultValue={category?.description ?? ''}
                        />
                    </Field>
                    <div>
                        <Button type="submit" disabled={processing}>
                            {category ? 'Save category' : 'Add category'}
                        </Button>
                    </div>
                </>
            )}
        </Form>
    );
}
