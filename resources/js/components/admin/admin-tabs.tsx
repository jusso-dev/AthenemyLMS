import { usePage } from '@inertiajs/react';

import { TabNav } from '@/components/ui/tab-nav';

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
        <TabNav
            label="Site admin sections"
            className="mb-6"
            items={tabs.map((tab) => ({ ...tab, active: path === tab.href }))}
        />
    );
}
