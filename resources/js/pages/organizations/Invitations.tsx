import { Form, router } from '@inertiajs/react';

import { OrganizationShell } from '@/components/organizations/organization-shell';
import { orgRoles, type OrgRole, type Organization } from '@/components/organizations/types';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, Select } from '@/components/ui/form';
import { EmptyState, Table, Td, Th } from '@/components/ui/misc';
import { formatDate } from '@/lib/utils';

interface Invitation {
    id: number;
    email: string;
    role: OrgRole;
    status: 'pending' | 'accepted' | 'revoked' | 'expired';
    expires_at: string;
    accepted_at: string | null;
    created_at: string;
}

interface Props {
    organization: Organization;
    invitations: Invitation[];
    viewer_role: OrgRole | null;
    expiry_days: number;
}

const statusVariant = { pending: 'warning', accepted: 'success', revoked: 'secondary', expired: 'secondary' } as const;

export default function Invitations({ organization, invitations, viewer_role, expiry_days }: Props) {
    const now = Date.now();

    return (
        <OrganizationShell
            organization={organization}
            viewerRole={viewer_role}
            title="Invitations"
            description={`Invite people by email. Links expire after ${expiry_days} days.`}
        >
            <div className="grid gap-6 lg:grid-cols-[22rem_1fr]">
                <Card className="self-start">
                    <CardHeader>
                        <CardTitle>Invite someone</CardTitle>
                    </CardHeader>
                    <CardContent>
                        <Form
                            action={`/dashboard/organizations/${organization.id}/invitations`}
                            method="post"
                            resetOnSuccess
                            options={{ preserveScroll: true }}
                            className="grid gap-4"
                        >
                            {({ errors, processing }) => (
                                <>
                                    <Field label="Email" htmlFor="email" error={errors.email}>
                                        <Input id="email" name="email" type="email" required />
                                    </Field>
                                    <Field label="Role" htmlFor="role" error={errors.role}>
                                        <Select id="role" name="role" defaultValue="member">
                                            {orgRoles
                                                .filter((role) => role.value !== 'owner' || viewer_role === 'owner')
                                                .map((role) => (
                                                    <option key={role.value} value={role.value}>
                                                        {role.label}
                                                    </option>
                                                ))}
                                        </Select>
                                    </Field>
                                    <Button type="submit" disabled={processing}>
                                        {processing ? 'Sending…' : 'Send invitation'}
                                    </Button>
                                </>
                            )}
                        </Form>
                    </CardContent>
                </Card>

                {invitations.length === 0 ? (
                    <EmptyState
                        title="No invitations yet"
                        description="Invitations you send appear here with their status."
                    />
                ) : (
                    <Table>
                        <thead>
                            <tr>
                                <Th>Email</Th>
                                <Th>Role</Th>
                                <Th>Status</Th>
                                <Th>Expires</Th>
                                <Th className="text-right">
                                    <span className="sr-only">Actions</span>
                                </Th>
                            </tr>
                        </thead>
                        <tbody>
                            {invitations.map((invitation) => {
                                const expired =
                                    invitation.status === 'pending' && new Date(invitation.expires_at).getTime() < now;
                                const status = expired ? 'expired' : invitation.status;
                                return (
                                    <tr key={invitation.id}>
                                        <Td className="font-medium">{invitation.email}</Td>
                                        <Td className="capitalize">{invitation.role}</Td>
                                        <Td>
                                            <Badge variant={statusVariant[status]} className="capitalize">
                                                {status}
                                            </Badge>
                                        </Td>
                                        <Td>{formatDate(invitation.expires_at)}</Td>
                                        <Td className="text-right whitespace-nowrap">
                                            {invitation.status === 'pending' || invitation.status === 'expired' ? (
                                                <div className="flex justify-end gap-2">
                                                    <Button
                                                        size="sm"
                                                        variant="outline"
                                                        onClick={() =>
                                                            router.post(
                                                                `/dashboard/organization/invitations/${invitation.id}/resend`,
                                                                {},
                                                                { preserveScroll: true },
                                                            )
                                                        }
                                                    >
                                                        Resend
                                                    </Button>
                                                    {invitation.status === 'pending' ? (
                                                        <Button
                                                            size="sm"
                                                            variant="ghost"
                                                            onClick={() => {
                                                                if (
                                                                    confirm(
                                                                        `Revoke the invitation for ${invitation.email}?`,
                                                                    )
                                                                ) {
                                                                    router.delete(
                                                                        `/dashboard/organization/invitations/${invitation.id}`,
                                                                        {
                                                                            preserveScroll: true,
                                                                        },
                                                                    );
                                                                }
                                                            }}
                                                        >
                                                            Revoke
                                                        </Button>
                                                    ) : null}
                                                </div>
                                            ) : null}
                                        </Td>
                                    </tr>
                                );
                            })}
                        </tbody>
                    </Table>
                )}
            </div>
        </OrganizationShell>
    );
}
