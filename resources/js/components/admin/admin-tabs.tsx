import { Link, usePage } from '@inertiajs/react';

import { cn } from '@/lib/utils';

const tabs = [
    { href: '/dashboard/admin', label: 'Overview' },
    { href: '/dashboard/admin/users', label: 'Users' },
    { href: '/dashboard/admin/organizations', label: 'Organisations' },
    { href: '/dashboard/admin/health', label: 'Health' },
    { href: '/dashboard/admin/logs', label: 'Logs' },
    { href: '/dashboard/admin/imports', label: 'Bulk import' },
    { href: '/dashboard/admin/lti-tools', label: 'External tools' },
    { href: '/dashboard/admin/message-reports', label: 'Reported messages' },
];

export function AdminTabs() {
    const path = usePage().url.split('?')[0];

    return (
        <nav aria-label="Site admin sections" className="mb-6 flex gap-1 overflow-x-auto border-b">
            {tabs.map((tab) => (
                <Link
                    key={tab.href}
                    href={tab.href}
                    aria-current={path === tab.href ? 'page' : undefined}
                    className={cn(
                        '-mb-px border-b-2 px-3 py-2 text-sm font-medium whitespace-nowrap text-muted-foreground hover:text-foreground',
                        path === tab.href ? 'border-gold text-foreground' : 'border-transparent',
                    )}
                >
                    {tab.label}
                </Link>
            ))}
        </nav>
    );
}
