import { Form, Link } from '@inertiajs/react';

import { AdminTabs } from '@/components/admin/admin-tabs';
import { Pagination, type Paginator } from '@/components/admin/pagination';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/form';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDate } from '@/lib/utils';

interface Row {
    id: number;
    name: string;
    slug: string;
    support_email: string | null;
    created_at: string;
    members: number;
    courses: number;
}

export default function AdminOrganizations({
    organizations,
    filters,
}: {
    organizations: Paginator<Row>;
    filters: { search: string | null };
}) {
    return (
        <AppLayout title="Organisations · Site admin">
            <PageHeader
                eyebrow="Platform"
                title="Organisations"
                description="Every tenant on this Athenemy instance."
            />
            <AdminTabs />
            <Form action="/dashboard/admin/organizations" method="get" className="mb-4 flex max-w-lg gap-2">
                <label htmlFor="search" className="sr-only">
                    Search organisations
                </label>
                <Input
                    id="search"
                    name="search"
                    type="search"
                    placeholder="Search by name or slug"
                    defaultValue={filters.search ?? ''}
                />
                <Button type="submit">Search</Button>
            </Form>
            {organizations.data.length === 0 ? (
                <EmptyState title="No organisations" />
            ) : (
                <Table>
                    <thead>
                        <tr>
                            <Th>Organisation</Th>
                            <Th>Members</Th>
                            <Th>Courses</Th>
                            <Th>Created</Th>
                            <Th className="text-right">
                                <span className="sr-only">Actions</span>
                            </Th>
                        </tr>
                    </thead>
                    <tbody>
                        {organizations.data.map((org) => (
                            <tr key={org.id}>
                                <Td>
                                    <div className="font-medium">{org.name}</div>
                                    <div className="font-mono text-xs text-muted-foreground">/s/{org.slug}</div>
                                </Td>
                                <Td className="tabular-nums">{org.members}</Td>
                                <Td className="tabular-nums">{org.courses}</Td>
                                <Td>{formatDate(org.created_at)}</Td>
                                <Td className="text-right whitespace-nowrap">
                                    <Link
                                        href={`/dashboard/organization?organization=${org.id}`}
                                        className="text-sm text-primary hover:underline"
                                    >
                                        Manage
                                    </Link>
                                </Td>
                            </tr>
                        ))}
                    </tbody>
                </Table>
            )}
            <Pagination paginator={organizations} />
        </AppLayout>
    );
}
