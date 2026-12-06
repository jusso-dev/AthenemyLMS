import { Form, router } from '@inertiajs/react';
import { Trash2, UserMinus, Users } from 'lucide-react';

import { StructureNav, type StructureCourse } from '@/components/course_structure/structure-nav';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input, InputError, Select, Textarea } from '@/components/ui/form';
import { EmptyState } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

interface Learner {
    id: number;
    name: string;
    email: string;
    groups: number[];
}

interface Props {
    course: StructureCourse;
    groups: { id: number; name: string; description: string | null; members: number[] }[];
    groupings: { id: number; name: string; description: string | null; groups: number[] }[];
    learners: Learner[];
}

export default function Groups({ course, groups, groupings, learners }: Props) {
    const base = `/dashboard/courses/${course.slug}`;
    const byId = new Map(learners.map((learner) => [learner.id, learner]));
    const ungrouped = learners.filter((learner) => learner.groups.length === 0).length;

    return (
        <AppLayout title={`${course.title} · Groups`}>
            <StructureNav course={course} />
            <div className="grid gap-6 lg:grid-cols-[1fr_22rem]">
                <div className="grid content-start gap-4">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                        <h1 className="font-serif text-2xl font-semibold">Groups</h1>
                        <p className="text-sm text-muted-foreground">
                            {groups.length} groups · {learners.length} participants · {ungrouped} not in a group
                        </p>
                    </div>
                    {groups.length === 0 ? (
                        <EmptyState
                            icon={<Users className="h-8 w-8" />}
                            title="No groups yet"
                            description="Create groups by hand, auto-create them, or import a CSV."
                        />
                    ) : null}
                    {groups.map((group) => (
                        <Card key={group.id} role="region" aria-label={`Group ${group.name}`}>
                            <CardHeader className="flex-row items-start justify-between gap-2 pb-2">
                                <div>
                                    <CardTitle className="text-base">{group.name}</CardTitle>
                                    {group.description ? (
                                        <p className="text-sm text-muted-foreground">{group.description}</p>
                                    ) : null}
                                </div>
                                <Button
                                    size="icon"
                                    variant="ghost"
                                    className="h-8 w-8 text-destructive"
                                    aria-label={`Delete group ${group.name}`}
                                    onClick={() => {
                                        if (confirm(`Delete ${group.name}? Members stay enrolled.`)) {
                                            router.delete(`${base}/groups/${group.id}`, { preserveScroll: true });
                                        }
                                    }}
                                >
                                    <Trash2 className="h-4 w-4" />
                                </Button>
                            </CardHeader>
                            <CardContent className="grid gap-3">
                                {group.members.length === 0 ? (
                                    <p className="text-sm text-muted-foreground">No members yet.</p>
                                ) : (
                                    <ul className="flex flex-wrap gap-2" aria-label={`Members of ${group.name}`}>
                                        {group.members.map((id) => {
                                            const learner = byId.get(id);
                                            return (
                                                <li key={id}>
                                                    <Badge variant="secondary" className="gap-1">
                                                        {learner?.name ?? `User ${id}`}
                                                        <button
                                                            type="button"
                                                            aria-label={`Remove ${learner?.name ?? id} from ${group.name}`}
                                                            onClick={() =>
                                                                router.delete(
                                                                    `${base}/groups/${group.id}/members/${id}`,
                                                                    {
                                                                        preserveScroll: true,
                                                                    },
                                                                )
                                                            }
                                                        >
                                                            <UserMinus className="h-3 w-3" aria-hidden="true" />
                                                        </button>
                                                    </Badge>
                                                </li>
                                            );
                                        })}
                                    </ul>
                                )}
                                <Form
                                    action={`${base}/groups/${group.id}/members`}
                                    method="post"
                                    className="flex gap-2"
                                    options={{ preserveScroll: true }}
                                    errorBag={`group-${group.id}`}
                                >
                                    {({ errors, processing }) => (
                                        <>
                                            <input type="hidden" name="_form" value={`group-${group.id}`} />
                                            <Select
                                                name="user_id"
                                                aria-label={`Add a participant to ${group.name}`}
                                                className="h-9"
                                                required
                                                defaultValue=""
                                            >
                                                <option value="" disabled>
                                                    Add a participant…
                                                </option>
                                                {learners
                                                    .filter((learner) => !group.members.includes(learner.id))
                                                    .map((learner) => (
                                                        <option key={learner.id} value={learner.id}>
                                                            {learner.name} ({learner.email})
                                                        </option>
                                                    ))}
                                            </Select>
                                            <Button type="submit" size="sm" disabled={processing}>
                                                Add
                                            </Button>
                                            <InputError message={errors.user_id} />
                                        </>
                                    )}
                                </Form>
                            </CardContent>
                        </Card>
                    ))}

                    <Card>
                        <CardHeader>
                            <CardTitle className="text-base">Groupings</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-4">
                            <p className="text-sm text-muted-foreground">
                                A grouping is a set of groups, e.g. “Morning cohorts”. Use it in restrict access.
                            </p>
                            {groupings.map((grouping) => (
                                <div
                                    key={grouping.id}
                                    className="flex items-start justify-between gap-2 rounded-md border p-3"
                                >
                                    <div>
                                        <p className="font-medium">{grouping.name}</p>
                                        <p className="text-sm text-muted-foreground">
                                            {grouping.groups
                                                .map((id) => groups.find((group) => group.id === id)?.name)
                                                .filter(Boolean)
                                                .join(', ') || 'No groups'}
                                        </p>
                                    </div>
                                    <Button
                                        size="icon"
                                        variant="ghost"
                                        className="h-8 w-8 text-destructive"
                                        aria-label={`Delete grouping ${grouping.name}`}
                                        onClick={() =>
                                            router.delete(`${base}/groupings/${grouping.id}`, { preserveScroll: true })
                                        }
                                    >
                                        <Trash2 className="h-4 w-4" />
                                    </Button>
                                </div>
                            ))}
                            <Form
                                action={`${base}/groupings`}
                                method="post"
                                className="grid gap-3"
                                resetOnSuccess
                                options={{ preserveScroll: true }}
                                errorBag="grouping"
                            >
                                {({ errors, processing }) => (
                                    <>
                                        <input type="hidden" name="_form" value="grouping" />
                                        <Field label="Grouping name" htmlFor="grouping-name" error={errors.name}>
                                            <Input id="grouping-name" name="name" required />
                                        </Field>
                                        <fieldset className="flex flex-wrap gap-3">
                                            <legend className="mb-1 text-sm font-medium">Groups</legend>
                                            {groups.map((group) => (
                                                <Checkbox
                                                    key={group.id}
                                                    name="groups[]"
                                                    value={group.id}
                                                    label={group.name}
                                                />
                                            ))}
                                        </fieldset>
                                        <InputError message={errors.groups} />
                                        <div>
                                            <Button type="submit" size="sm" disabled={processing}>
                                                Create grouping
                                            </Button>
                                        </div>
                                    </>
                                )}
                            </Form>
                        </CardContent>
                    </Card>
                </div>

                <aside className="grid content-start gap-4">
                    <Card>
                        <CardHeader>
                            <CardTitle className="text-base">Group mode</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <Form
                                action={`${base}/group-mode`}
                                method="put"
                                className="grid gap-3"
                                options={{ preserveScroll: true }}
                            >
                                {({ processing }) => (
                                    <>
                                        <Field label="Course group mode" htmlFor="group_mode">
                                            <Select id="group_mode" name="group_mode" defaultValue={course.group_mode}>
                                                <option value="none">No groups — everyone works together</option>
                                                <option value="separate">Separate groups — see only your group</option>
                                                <option value="visible">
                                                    Visible groups — see others, post in yours
                                                </option>
                                            </Select>
                                        </Field>
                                        <Checkbox
                                            name="group_mode_forced"
                                            value="1"
                                            defaultChecked={course.group_mode_forced}
                                            label="Force this mode on every activity"
                                        />
                                        <div>
                                            <Button type="submit" size="sm" disabled={processing}>
                                                Save group mode
                                            </Button>
                                        </div>
                                    </>
                                )}
                            </Form>
                        </CardContent>
                    </Card>

                    <Card>
                        <CardHeader>
                            <CardTitle className="text-base">Create a group</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <Form
                                action={`${base}/groups`}
                                method="post"
                                className="grid gap-3"
                                resetOnSuccess
                                options={{ preserveScroll: true }}
                                errorBag="new-group"
                            >
                                {({ errors, processing }) => (
                                    <>
                                        <input type="hidden" name="_form" value="new-group" />
                                        <Field label="Group name" htmlFor="group-name" error={errors.name}>
                                            <Input id="group-name" name="name" required />
                                        </Field>
                                        <Field
                                            label="Description"
                                            htmlFor="group-description"
                                            error={errors.description}
                                        >
                                            <Textarea id="group-description" name="description" rows={2} />
                                        </Field>
                                        <div>
                                            <Button type="submit" size="sm" disabled={processing}>
                                                Create group
                                            </Button>
                                        </div>
                                    </>
                                )}
                            </Form>
                        </CardContent>
                    </Card>

                    <Card>
                        <CardHeader>
                            <CardTitle className="text-base">Auto-create groups</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <Form
                                action={`${base}/groups/auto`}
                                method="post"
                                className="grid gap-3"
                                options={{ preserveScroll: true }}
                                errorBag="auto"
                            >
                                {({ errors, processing }) => (
                                    <>
                                        <input type="hidden" name="_form" value="auto" />
                                        <Field label="Name prefix" htmlFor="auto-prefix" error={errors.prefix}>
                                            <Input id="auto-prefix" name="prefix" defaultValue="Group" required />
                                        </Field>
                                        <div className="grid grid-cols-2 gap-2">
                                            <Field label="Split by" htmlFor="auto-split" error={errors.split}>
                                                <Select id="auto-split" name="split" defaultValue="count">
                                                    <option value="count">Number of groups</option>
                                                    <option value="size">Members per group</option>
                                                </Select>
                                            </Field>
                                            <Field label="Number" htmlFor="auto-number" error={errors.number}>
                                                <Input
                                                    id="auto-number"
                                                    name="number"
                                                    type="number"
                                                    min={1}
                                                    defaultValue={2}
                                                    required
                                                />
                                            </Field>
                                        </div>
                                        <Checkbox name="shuffle" value="1" label="Shuffle learners" />
                                        <Checkbox
                                            name="ungrouped_only"
                                            value="1"
                                            defaultChecked
                                            label="Only learners not in a group"
                                        />
                                        <div>
                                            <Button type="submit" size="sm" disabled={processing}>
                                                Auto-create
                                            </Button>
                                        </div>
                                    </>
                                )}
                            </Form>
                        </CardContent>
                    </Card>

                    <Card>
                        <CardHeader>
                            <CardTitle className="text-base">Import from CSV</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <Form
                                action={`${base}/groups/import`}
                                method="post"
                                className="grid gap-3"
                                resetOnSuccess
                                options={{ preserveScroll: true }}
                                errorBag="import"
                            >
                                {({ errors, processing }) => (
                                    <>
                                        <input type="hidden" name="_form" value="import" />
                                        <Field
                                            label="email,group lines"
                                            htmlFor="group-csv"
                                            hint="One learner per line. Missing groups are created."
                                            error={errors.csv}
                                        >
                                            <Textarea
                                                id="group-csv"
                                                name="csv"
                                                rows={4}
                                                placeholder={'email,group\nsam@example.com,Blue team'}
                                                required
                                            />
                                        </Field>
                                        <div>
                                            <Button type="submit" size="sm" disabled={processing}>
                                                Import
                                            </Button>
                                        </div>
                                    </>
                                )}
                            </Form>
                        </CardContent>
                    </Card>
                </aside>
            </div>
        </AppLayout>
    );
}
