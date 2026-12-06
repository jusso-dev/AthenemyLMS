import { Form, usePage } from '@inertiajs/react';

import { OrganizationShell } from '@/components/organizations/organization-shell';
import type { OrgRole, Organization } from '@/components/organizations/types';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, Select } from '@/components/ui/form';
import type { SharedProps } from '@/types';

export default function OrganizationSettings({
    organization,
    viewer_role,
}: {
    organization: Organization;
    viewer_role: OrgRole | null;
}) {
    return (
        <OrganizationShell organization={organization} viewerRole={viewer_role} title="Organisation settings">
            <Card className="max-w-2xl">
                <CardHeader>
                    <CardTitle>Details</CardTitle>
                </CardHeader>
                <CardContent>
                    <Form action={`/dashboard/organizations/${organization.id}`} method="put" className="grid gap-4">
                        {({ errors, processing }) => (
                            <>
                                <Field label="Name" htmlFor="name" error={errors.name}>
                                    <Input id="name" name="name" defaultValue={organization.name} required />
                                </Field>
                                <Field
                                    label="Slug"
                                    htmlFor="slug"
                                    error={errors.slug}
                                    hint={`Your public portal lives at /s/${organization.slug}. Changing it breaks existing links.`}
                                >
                                    <Input
                                        id="slug"
                                        name="slug"
                                        defaultValue={organization.slug}
                                        required
                                        pattern="[a-z0-9_-]+"
                                    />
                                </Field>
                                <Field label="Support email" htmlFor="support_email" error={errors.support_email}>
                                    <Input
                                        id="support_email"
                                        name="support_email"
                                        type="email"
                                        defaultValue={organization.support_email ?? ''}
                                    />
                                </Field>
                                <div>
                                    <Button type="submit" disabled={processing}>
                                        Save settings
                                    </Button>
                                </div>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>
            <OrganizationLanguage organization={organization} />
        </OrganizationShell>
    );
}

function OrganizationLanguage({ organization }: { organization: Organization }) {
    const { locales } = usePage<SharedProps>().props;

    return (
        <Card className="mt-6 max-w-2xl">
            <CardHeader>
                <CardTitle>Default language</CardTitle>
            </CardHeader>
            <CardContent>
                <Form
                    action={`/dashboard/organizations/${organization.id}/locale`}
                    method="put"
                    className="grid gap-3 sm:grid-cols-[1fr_auto] sm:items-end"
                >
                    {({ errors, processing }) => (
                        <>
                            <Field
                                label="Language for members who haven't chosen one"
                                htmlFor="default_locale"
                                error={errors.locale}
                            >
                                <Select
                                    id="default_locale"
                                    name="locale"
                                    defaultValue={organization.default_locale ?? ''}
                                >
                                    <option value="">English (site default)</option>
                                    {locales.map((locale) => (
                                        <option key={locale.code} value={locale.code} lang={locale.code}>
                                            {locale.label}
                                        </option>
                                    ))}
                                </Select>
                            </Field>
                            <Button type="submit" disabled={processing}>
                                Save language
                            </Button>
                        </>
                    )}
                </Form>
            </CardContent>
        </Card>
    );
}
