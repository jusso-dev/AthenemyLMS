import { Form, router } from '@inertiajs/react';
import { useState } from 'react';

import { OrganizationShell } from '@/components/organizations/organization-shell';
import type { CustomRole, OrgRole, Organization } from '@/components/organizations/types';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, InputError, Select, Textarea } from '@/components/ui/form';
import { EmptyState } from '@/components/ui/misc';

interface Capability {
    key: string;
    group: string;
    label: string;
}

interface Preset {
    key: string;
    label: string;
    capabilities: string[];
}

interface Props {
    organization: Organization;
    roles: CustomRole[];
    viewer_role: OrgRole | null;
    capabilities: Capability[];
    presets: Preset[];
}

function groupCapabilities(capabilities: Capability[]) {
    return capabilities.reduce<Record<string, Capability[]>>((groups, capability) => {
        (groups[capability.group] ??= []).push(capability);
        return groups;
    }, {});
}

function RoleEditor({
    action,
    method,
    role,
    capabilities,
    presets,
    submitLabel,
}: {
    action: string;
    method: 'post' | 'put';
    role?: CustomRole;
    capabilities: Capability[];
    presets: Preset[];
    submitLabel: string;
}) {
    const [selected, setSelected] = useState<string[]>(role?.capabilities ?? []);
    const groups = groupCapabilities(capabilities);
    const idPrefix = role ? `role-${role.id}` : 'new-role';

    function toggle(key: string, checked: boolean) {
        setSelected((current) => (checked ? [...current, key] : current.filter((item) => item !== key)));
    }

    return (
        <Form
            action={action}
            method={method}
            options={{ preserveScroll: true }}
            resetOnSuccess={!role}
            className="grid gap-4"
        >
            {({ errors, processing }) => (
                <>
                    <div className="grid gap-4 sm:grid-cols-2">
                        <Field label="Role name" htmlFor={`${idPrefix}-name`} error={errors.name}>
                            <Input
                                id={`${idPrefix}-name`}
                                name="name"
                                defaultValue={role?.name}
                                required
                                maxLength={80}
                            />
                        </Field>
                        <Field label="Start from a preset" htmlFor={`${idPrefix}-preset`}>
                            <Select
                                id={`${idPrefix}-preset`}
                                defaultValue=""
                                onChange={(event) => {
                                    const preset = presets.find((item) => item.key === event.target.value);
                                    if (preset) setSelected([...preset.capabilities]);
                                }}
                            >
                                <option value="">Choose a preset…</option>
                                {presets.map((preset) => (
                                    <option key={preset.key} value={preset.key}>
                                        {preset.label}
                                    </option>
                                ))}
                            </Select>
                        </Field>
                    </div>
                    <Field label="Description" htmlFor={`${idPrefix}-description`} error={errors.description}>
                        <Textarea
                            id={`${idPrefix}-description`}
                            name="description"
                            defaultValue={role?.description ?? ''}
                            className="min-h-16"
                        />
                    </Field>
                    <fieldset className="grid gap-4 sm:grid-cols-2">
                        <legend className="mb-2 text-sm font-medium">Capabilities ({selected.length})</legend>
                        {Object.entries(groups).map(([group, items]) => (
                            <div key={group} className="rounded-md border p-3">
                                <div className="mb-2 text-xs font-semibold tracking-wide text-muted-foreground uppercase">
                                    {group}
                                </div>
                                <div className="grid gap-1.5">
                                    {items.map((capability) => (
                                        <label key={capability.key} className="flex items-start gap-2 text-sm">
                                            <input
                                                type="checkbox"
                                                name="capabilities[]"
                                                value={capability.key}
                                                checked={selected.includes(capability.key)}
                                                onChange={(event) => toggle(capability.key, event.target.checked)}
                                                className="mt-0.5 h-4 w-4 accent-[var(--primary)]"
                                            />
                                            <span>
                                                {capability.label}
                                                <span className="block font-mono text-xs text-muted-foreground">
                                                    {capability.key}
                                                </span>
                                            </span>
                                        </label>
                                    ))}
                                </div>
                            </div>
                        ))}
                    </fieldset>
                    <InputError message={errors.capabilities} />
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

export default function Roles({ organization, roles, viewer_role, capabilities, presets }: Props) {
    const [editing, setEditing] = useState<number | null>(null);

    return (
        <OrganizationShell
            organization={organization}
            viewerRole={viewer_role}
            title="Custom roles"
            description="Build capability-based roles on top of owner, admin, instructor and member, then assign them from the Members tab."
        >
            <div className="grid gap-6">
                <Card>
                    <CardHeader>
                        <CardTitle>New role</CardTitle>
                        <CardDescription>Pick a preset, then tick or untick individual capabilities.</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <RoleEditor
                            action={`/dashboard/organizations/${organization.id}/roles`}
                            method="post"
                            capabilities={capabilities}
                            presets={presets}
                            submitLabel="Create role"
                        />
                    </CardContent>
                </Card>

                {roles.length === 0 ? (
                    <EmptyState title="No custom roles yet" description="Roles you create appear here." />
                ) : (
                    roles.map((role) => (
                        <Card key={role.id}>
                            <CardHeader className="flex-row items-start justify-between gap-4">
                                <div>
                                    <CardTitle>{role.name}</CardTitle>
                                    {role.description ? <CardDescription>{role.description}</CardDescription> : null}
                                    <div className="mt-2 flex flex-wrap gap-1">
                                        {role.capabilities.map((key) => (
                                            <Badge key={key} variant="outline" className="font-mono">
                                                {key}
                                            </Badge>
                                        ))}
                                    </div>
                                </div>
                                <div className="flex gap-2">
                                    <Button
                                        size="sm"
                                        variant="outline"
                                        onClick={() => setEditing(editing === role.id ? null : role.id)}
                                    >
                                        {editing === role.id ? 'Close' : 'Edit'}
                                    </Button>
                                    <Button
                                        size="sm"
                                        variant="ghost"
                                        onClick={() => {
                                            if (
                                                confirm(`Delete the "${role.name}" role? Members keep their base role.`)
                                            ) {
                                                router.delete(`/dashboard/organization/roles/${role.id}`, {
                                                    preserveScroll: true,
                                                });
                                            }
                                        }}
                                    >
                                        Delete
                                    </Button>
                                </div>
                            </CardHeader>
                            {editing === role.id ? (
                                <CardContent>
                                    <RoleEditor
                                        action={`/dashboard/organization/roles/${role.id}`}
                                        method="put"
                                        role={role}
                                        capabilities={capabilities}
                                        presets={presets}
                                        submitLabel="Save role"
                                    />
                                </CardContent>
                            ) : null}
                        </Card>
                    ))
                )}
            </div>
        </OrganizationShell>
    );
}
