import { Form } from '@inertiajs/react';
import { KeyRound, Trash2 } from 'lucide-react';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input, Select } from '@/components/ui/form';
import { PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

interface Tool {
    id: number;
    organization_id: number | null;
    name: string;
    client_id: string;
    issuer: string;
    launch_url: string;
    deployment_id: string;
    services: string[];
}

interface Props {
    tools: Tool[];
    services: { key: string; label: string }[];
    platform: { issuer: string; jwks_url: string; auth_url: string; token_url: string; kid: string };
    can_rotate: boolean;
    organizations: number[];
}

const fields = [
    ['name', 'Name', 'text'],
    ['client_id', 'Client ID', 'text'],
    ['issuer', 'Tool issuer URL', 'url'],
    ['jwks_url', 'Tool JWKS URL', 'url'],
    ['login_url', 'OIDC login initiation URL', 'url'],
    ['launch_url', 'Launch (redirect) URL', 'url'],
    ['deep_link_url', 'Deep linking URL (optional)', 'url'],
    ['deployment_id', 'Deployment ID', 'text'],
] as const;

export default function LtiTools({ tools, services, platform, can_rotate, organizations }: Props) {
    return (
        <AppLayout title="External tools (LTI 1.3)">
            <PageHeader
                eyebrow="Site admin"
                title="External tools"
                description="Register LTI 1.3 Advantage tools. Teachers add them to courses as activities; grades flow back into the gradebook."
            />
            <div className="grid gap-6 lg:grid-cols-[1fr_380px]">
                <Card>
                    <CardHeader>
                        <CardTitle>Register a tool</CardTitle>
                        <CardDescription>Values come from the tool provider's LTI 1.3 configuration.</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <Form
                            action="/dashboard/admin/lti-tools"
                            method="post"
                            resetOnSuccess
                            className="grid gap-4 sm:grid-cols-2"
                        >
                            {({ errors, processing }) => (
                                <>
                                    {fields.map(([name, label, type]) => (
                                        <Field key={name} label={label} htmlFor={`tool-${name}`} error={errors[name]}>
                                            <Input
                                                id={`tool-${name}`}
                                                name={name}
                                                type={type}
                                                required={name !== 'deep_link_url'}
                                            />
                                        </Field>
                                    ))}
                                    {organizations.length > 0 && !can_rotate ? (
                                        <Field
                                            label="Organisation"
                                            htmlFor="tool-organization"
                                            error={errors.organization_id}
                                        >
                                            <Select id="tool-organization" name="organization_id">
                                                {organizations.map((id) => (
                                                    <option key={id} value={id}>
                                                        Organisation #{id}
                                                    </option>
                                                ))}
                                            </Select>
                                        </Field>
                                    ) : null}
                                    <fieldset className="grid gap-2 sm:col-span-2">
                                        <legend className="mb-1 text-sm font-medium">Services</legend>
                                        {services.map((service) => (
                                            <Checkbox
                                                key={service.key}
                                                name="services[]"
                                                value={service.key}
                                                label={service.label}
                                                defaultChecked
                                            />
                                        ))}
                                    </fieldset>
                                    <div className="sm:col-span-2">
                                        <Button type="submit" disabled={processing}>
                                            Register tool
                                        </Button>
                                    </div>
                                </>
                            )}
                        </Form>
                    </CardContent>
                </Card>
                <Card className="h-fit">
                    <CardHeader>
                        <CardTitle className="flex items-center gap-2 text-base">
                            <KeyRound className="h-4 w-4" aria-hidden="true" /> Platform details
                        </CardTitle>
                        <CardDescription>Give these to the tool provider.</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <dl className="grid gap-2 text-sm">
                            {(
                                [
                                    ['Issuer', platform.issuer],
                                    ['Public keyset (JWKS)', platform.jwks_url],
                                    ['Authentication URL', platform.auth_url],
                                    ['Access token URL', platform.token_url],
                                    ['Current key ID', platform.kid],
                                ] as const
                            ).map(([label, value]) => (
                                <div key={label}>
                                    <dt className="text-muted-foreground">{label}</dt>
                                    <dd className="font-mono text-xs break-all">{value}</dd>
                                </div>
                            ))}
                        </dl>
                        {can_rotate ? (
                            <Form action="/dashboard/admin/lti-keys" method="post" className="mt-4">
                                <Button type="submit" variant="outline" size="sm">
                                    Rotate signing key
                                </Button>
                            </Form>
                        ) : null}
                    </CardContent>
                </Card>
            </div>
            <section className="mt-8" aria-labelledby="registered-tools">
                <h2 id="registered-tools" className="mb-3 font-semibold">
                    Registered tools
                </h2>
                <Table>
                    <thead>
                        <tr>
                            <Th>Name</Th>
                            <Th>Client ID</Th>
                            <Th>Services</Th>
                            <Th>
                                <span className="sr-only">Actions</span>
                            </Th>
                        </tr>
                    </thead>
                    <tbody>
                        {tools.length === 0 ? (
                            <tr>
                                <Td colSpan={4} className="text-muted-foreground">
                                    No tools registered yet.
                                </Td>
                            </tr>
                        ) : null}
                        {tools.map((tool) => (
                            <tr key={tool.id}>
                                <Td className="font-medium">{tool.name}</Td>
                                <Td className="font-mono text-xs">{tool.client_id}</Td>
                                <Td>
                                    <span className="flex flex-wrap gap-1">
                                        {tool.services.map((service) => (
                                            <Badge key={service} variant="outline">
                                                {service}
                                            </Badge>
                                        ))}
                                    </span>
                                </Td>
                                <Td>
                                    <Form action={`/dashboard/admin/lti-tools/${tool.id}`} method="delete">
                                        <Button
                                            type="submit"
                                            variant="ghost"
                                            size="icon"
                                            aria-label={`Remove ${tool.name}`}
                                        >
                                            <Trash2 className="h-4 w-4" aria-hidden="true" />
                                        </Button>
                                    </Form>
                                </Td>
                            </tr>
                        ))}
                    </tbody>
                </Table>
            </section>
        </AppLayout>
    );
}
