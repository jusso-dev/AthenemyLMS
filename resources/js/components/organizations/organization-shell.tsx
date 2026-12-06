import { Link, router, usePage } from '@inertiajs/react';
import { Download } from 'lucide-react';
import type { ReactNode } from 'react';

import { Badge } from '@/components/ui/badge';
import { buttonClass, LinkButton } from '@/components/ui/button';
import { Select } from '@/components/ui/form';
import { PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { cn } from '@/lib/utils';
import type { SharedProps } from '@/types';

import type { OrgRole, Organization } from './types';

const tabs = [
    { href: '/dashboard/organization', label: 'Members', capability: 'members.manage' },
    { href: '/dashboard/organization/invitations', label: 'Invitations', capability: 'members.manage' },
    { href: '/dashboard/organization/roles', label: 'Roles', capability: 'roles.manage' },
    { href: '/dashboard/organization/privacy', label: 'Privacy', capability: 'privacy.manage' },
    { href: '/dashboard/organization/audit', label: 'Audit log', capability: 'audit.read' },
    { href: '/dashboard/organization/settings', label: 'Settings', capability: 'organization.manage' },
];

export function OrganizationShell({
    organization,
    viewerRole,
    title,
    description,
    actions,
    children,
}: {
    organization: Organization;
    viewerRole: OrgRole | null;
    title: string;
    description?: ReactNode;
    actions?: ReactNode;
    children: ReactNode;
}) {
    const { props, url } = usePage<SharedProps>();
    const path = url.split('?')[0];
    const managed = props.organizations.filter((org) => org.role === 'owner' || org.role === 'admin');
    const siteAdmin = props.auth.user?.role === 'admin';
    const capabilities = props.organizations.find((org) => org.id === organization.id)?.capabilities ?? [];
    const can = (capability: string) => siteAdmin || capabilities.includes(capability);

    return (
        <AppLayout title={`${title} · ${organization.name}`}>
            <PageHeader
                eyebrow={
                    <span className="flex items-center gap-2">
                        {organization.name}
                        {viewerRole ? <Badge variant="outline">{viewerRole}</Badge> : null}
                    </span>
                }
                title={title}
                description={description}
                actions={
                    <>
                        {managed.length > 1 ? (
                            <label className="flex items-center gap-2 text-sm">
                                <span className="sr-only">Switch organisation</span>
                                <Select
                                    value={organization.id}
                                    onChange={(event) => router.get(path, { organization: event.target.value })}
                                    className="w-56"
                                >
                                    {managed.map((org) => (
                                        <option key={org.id} value={org.id}>
                                            {org.name}
                                        </option>
                                    ))}
                                </Select>
                            </label>
                        ) : null}
                        {actions}
                        {can('records.export') ? (
                            <a
                                href={`/dashboard/organization/training-records/export?organization=${organization.id}`}
                                className={buttonClass('outline', 'sm')}
                            >
                                <Download className="h-4 w-4" aria-hidden="true" />
                                Training records
                            </a>
                        ) : null}
                        <LinkButton href="/onboarding/organization" variant="outline" size="sm">
                            New organisation
                        </LinkButton>
                    </>
                }
            />
            <nav aria-label="Organisation sections" className="mb-6 flex gap-1 overflow-x-auto border-b">
                {tabs
                    .filter((tab) => can(tab.capability))
                    .map((tab) => {
                        const active = path === tab.href;
                        return (
                            <Link
                                key={tab.href}
                                href={`${tab.href}?organization=${organization.id}`}
                                aria-current={active ? 'page' : undefined}
                                className={cn(
                                    '-mb-px border-b-2 px-3 py-2 text-sm font-medium whitespace-nowrap text-muted-foreground hover:text-foreground',
                                    active ? 'border-gold text-foreground' : 'border-transparent',
                                )}
                            >
                                {tab.label}
                            </Link>
                        );
                    })}
            </nav>
            {children}
        </AppLayout>
    );
}
