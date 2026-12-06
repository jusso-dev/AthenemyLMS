import { Form, router } from '@inertiajs/react';
import { Trash2 } from 'lucide-react';

import { OrganizationShell } from '@/components/organizations/organization-shell';
import { orgRoles, type CustomRole, type OrgRole, type Organization } from '@/components/organizations/types';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { InputError, Select } from '@/components/ui/form';
import { EmptyState, Table, Td, Th } from '@/components/ui/misc';
import { formatDate } from '@/lib/utils';

interface Member {
    id: number;
    role: OrgRole;
    custom_role_id: number | null;
    joined_at: string;
    user: { id: number; name: string; email: string; suspended: boolean };
}

interface Props {
    organization: Organization;
    members: Member[];
    roles: CustomRole[];
    viewer_role: OrgRole | null;
}

export default function Members({ organization, members, roles, viewer_role }: Props) {
    const owners = members.filter((member) => member.role === 'owner').length;

    return (
        <OrganizationShell
            organization={organization}
            viewerRole={viewer_role}
            title="Members"
            description="Change roles, assign custom capability roles, and remove people from the organisation."
        >
            {members.length === 0 ? (
                <EmptyState title="No members yet" description="Invite your team from the Invitations tab." />
            ) : (
                <Table>
                    <thead>
                        <tr>
                            <Th>Member</Th>
                            <Th>Role</Th>
                            <Th>Custom role</Th>
                            <Th>Joined</Th>
                            <Th className="text-right">
                                <span className="sr-only">Actions</span>
                            </Th>
                        </tr>
                    </thead>
                    <tbody>
                        {members.map((member) => {
                            const lastOwner = member.role === 'owner' && owners <= 1;
                            return (
                                <tr key={member.id}>
                                    <Td>
                                        <div className="font-medium">{member.user.name}</div>
                                        <div className="text-xs text-muted-foreground">{member.user.email}</div>
                                        {member.user.suspended ? (
                                            <Badge variant="destructive" className="mt-1">
                                                Suspended
                                            </Badge>
                                        ) : null}
                                    </Td>
                                    <Td colSpan={2}>
                                        <Form
                                            action={`/dashboard/organization/members/${member.id}`}
                                            method="put"
                                            options={{ preserveScroll: true }}
                                            className="flex flex-wrap items-center gap-2"
                                        >
                                            {({ errors, processing }) => (
                                                <>
                                                    <label className="sr-only" htmlFor={`role-${member.id}`}>
                                                        Role for {member.user.name}
                                                    </label>
                                                    <Select
                                                        id={`role-${member.id}`}
                                                        name="role"
                                                        defaultValue={member.role}
                                                        className="w-36"
                                                    >
                                                        {orgRoles.map((role) => (
                                                            <option key={role.value} value={role.value}>
                                                                {role.label}
                                                            </option>
                                                        ))}
                                                    </Select>
                                                    <label className="sr-only" htmlFor={`custom-${member.id}`}>
                                                        Custom role for {member.user.name}
                                                    </label>
                                                    <Select
                                                        id={`custom-${member.id}`}
                                                        name="custom_role_id"
                                                        defaultValue={member.custom_role_id ?? ''}
                                                        className="w-44"
                                                    >
                                                        <option value="">None</option>
                                                        {roles.map((role) => (
                                                            <option key={role.id} value={role.id}>
                                                                {role.name}
                                                            </option>
                                                        ))}
                                                    </Select>
                                                    <Button
                                                        type="submit"
                                                        size="sm"
                                                        variant="outline"
                                                        disabled={processing}
                                                    >
                                                        Save
                                                    </Button>
                                                    <InputError
                                                        message={errors.role ?? errors.custom_role_id}
                                                        className="w-full"
                                                    />
                                                </>
                                            )}
                                        </Form>
                                    </Td>
                                    <Td className="whitespace-nowrap">{formatDate(member.joined_at)}</Td>
                                    <Td className="text-right">
                                        <Button
                                            size="sm"
                                            variant="ghost"
                                            disabled={lastOwner}
                                            title={lastOwner ? 'The last owner cannot be removed' : undefined}
                                            aria-label={`Remove ${member.user.name}`}
                                            onClick={() => {
                                                if (confirm(`Remove ${member.user.name} from ${organization.name}?`)) {
                                                    router.delete(`/dashboard/organization/members/${member.id}`, {
                                                        preserveScroll: true,
                                                    });
                                                }
                                            }}
                                        >
                                            <Trash2 className="h-4 w-4" />
                                        </Button>
                                    </Td>
                                </tr>
                            );
                        })}
                    </tbody>
                </Table>
            )}
        </OrganizationShell>
    );
}
