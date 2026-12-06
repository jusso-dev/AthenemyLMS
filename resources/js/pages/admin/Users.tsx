import { Form, router, usePage } from '@inertiajs/react';

import { AdminTabs } from '@/components/admin/admin-tabs';
import { Pagination, type Paginator } from '@/components/admin/pagination';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Field, Input, InputError, Select } from '@/components/ui/form';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDate } from '@/lib/utils';
import type { Role, SharedProps } from '@/types';

interface AdminUser {
    id: number;
    name: string;
    email: string;
    role: Role;
    suspended_at: string | null;
    created_at: string;
}

interface Props {
    users: Paginator<AdminUser>;
    filters: { search: string | null; role: Role | null; status: string | null };
}

export default function AdminUsers({ users, filters }: Props) {
    const me = usePage<SharedProps>().props.auth.user;

    return (
        <AppLayout title="Users · Site admin">
            <PageHeader
                eyebrow="Platform"
                title="Users"
                description="Search accounts, change site roles, and suspend access."
            />
            <AdminTabs />
            <Form
                action="/dashboard/admin/users"
                method="get"
                className="mb-4 grid gap-3 rounded-lg border bg-card p-4 sm:grid-cols-4 sm:items-end"
            >
                <Field label="Search" htmlFor="search" className="sm:col-span-2">
                    <Input
                        id="search"
                        name="search"
                        type="search"
                        placeholder="Name or email"
                        defaultValue={filters.search ?? ''}
                    />
                </Field>
                <Field label="Role" htmlFor="role">
                    <Select id="role" name="role" defaultValue={filters.role ?? ''}>
                        <option value="">Any role</option>
                        <option value="student">Student</option>
                        <option value="instructor">Instructor</option>
                        <option value="admin">Admin</option>
                    </Select>
                </Field>
                <div className="flex items-end gap-2">
                    <Field label="Status" htmlFor="status" className="flex-1">
                        <Select id="status" name="status" defaultValue={filters.status ?? ''}>
                            <option value="">Any</option>
                            <option value="active">Active</option>
                            <option value="suspended">Suspended</option>
                        </Select>
                    </Field>
                    <Button type="submit">Filter</Button>
                </div>
            </Form>

            {users.data.length === 0 ? (
                <EmptyState title="No users match" />
            ) : (
                <Table>
                    <thead>
                        <tr>
                            <Th>User</Th>
                            <Th>Site role</Th>
                            <Th>Joined</Th>
                            <Th>Status</Th>
                            <Th className="text-right">
                                <span className="sr-only">Actions</span>
                            </Th>
                        </tr>
                    </thead>
                    <tbody>
                        {users.data.map((user) => (
                            <tr key={user.id}>
                                <Td>
                                    <div className="font-medium">{user.name}</div>
                                    <div className="text-xs text-muted-foreground">{user.email}</div>
                                </Td>
                                <Td>
                                    <Form
                                        action={`/dashboard/admin/users/${user.id}`}
                                        method="put"
                                        options={{ preserveScroll: true }}
                                        className="flex items-center gap-2"
                                    >
                                        {({ errors, processing }) => (
                                            <>
                                                <label className="sr-only" htmlFor={`role-${user.id}`}>
                                                    Site role for {user.name}
                                                </label>
                                                <Select
                                                    id={`role-${user.id}`}
                                                    name="role"
                                                    defaultValue={user.role}
                                                    className="w-36"
                                                >
                                                    <option value="student">Student</option>
                                                    <option value="instructor">Instructor</option>
                                                    <option value="admin">Admin</option>
                                                </Select>
                                                <Button type="submit" size="sm" variant="outline" disabled={processing}>
                                                    Save
                                                </Button>
                                                <InputError message={errors.role} />
                                            </>
                                        )}
                                    </Form>
                                </Td>
                                <Td className="whitespace-nowrap">{formatDate(user.created_at)}</Td>
                                <Td>
                                    {user.suspended_at ? (
                                        <Badge variant="destructive">Suspended</Badge>
                                    ) : (
                                        <Badge variant="success">Active</Badge>
                                    )}
                                </Td>
                                <Td className="text-right">
                                    {user.id === me?.id ? null : user.suspended_at ? (
                                        <Button
                                            size="sm"
                                            variant="outline"
                                            onClick={() =>
                                                router.delete(`/dashboard/admin/users/${user.id}/suspension`, {
                                                    preserveScroll: true,
                                                })
                                            }
                                        >
                                            Unsuspend
                                        </Button>
                                    ) : (
                                        <Button
                                            size="sm"
                                            variant="destructive"
                                            onClick={() => {
                                                if (confirm(`Suspend ${user.name}? They won't be able to sign in.`)) {
                                                    router.post(
                                                        `/dashboard/admin/users/${user.id}/suspension`,
                                                        {},
                                                        { preserveScroll: true },
                                                    );
                                                }
                                            }}
                                        >
                                            Suspend
                                        </Button>
                                    )}
                                </Td>
                            </tr>
                        ))}
                    </tbody>
                </Table>
            )}
            <Pagination paginator={users} />
        </AppLayout>
    );
}
