import { Head, Link, router, usePage } from '@inertiajs/react';
import {
    Award,
    BarChart3,
    Bell,
    BookOpen,
    Building2,
    CalendarDays,
    ClipboardCheck,
    CreditCard,
    GraduationCap,
    Home,
    KeyRound,
    LayoutTemplate,
    LibraryBig,
    LogOut,
    Menu,
    Network,
    Settings,
    ShieldCheck,
    Store,
    Target,
    Workflow,
    X,
    type LucideIcon,
} from 'lucide-react';
import { useState, type ReactNode } from 'react';

import { FlashMessage } from '@/components/flash';
import { Logo } from '@/components/logo';
import { cn } from '@/lib/utils';
import type { SharedProps } from '@/types';

interface NavItem {
    href: string;
    label: string;
    icon: LucideIcon;
    exact?: boolean;
    show?: (ctx: NavContext) => boolean;
}

interface NavContext {
    teach: boolean;
    admin: boolean;
    can: (capability: string) => boolean;
}

interface NavGroup {
    label: string;
    items: NavItem[];
}

const organisationCapabilities = [
    'organization.manage',
    'members.manage',
    'roles.manage',
    'privacy.manage',
    'audit.read',
    'records.export',
];

const groups: NavGroup[] = [
    {
        label: 'Learn',
        items: [
            { href: '/dashboard', label: 'Overview', icon: Home, exact: true },
            { href: '/dashboard/my-courses', label: 'My courses', icon: GraduationCap },
            { href: '/dashboard/calendar', label: 'Calendar', icon: CalendarDays },
            { href: '/dashboard/grades', label: 'Grades', icon: ClipboardCheck },
            { href: '/dashboard/my-badges', label: 'My badges', icon: Award },
            { href: '/dashboard/learning-plans', label: 'Learning plans', icon: Target, exact: true },
            { href: '/dashboard/notifications', label: 'Notifications', icon: Bell },
        ],
    },
    {
        label: 'Teach',
        items: [
            { href: '/dashboard/courses', label: 'Manage courses', icon: BookOpen, show: (c) => c.teach },
            { href: '/dashboard/library', label: 'Course library', icon: LibraryBig, show: (c) => c.teach },
            {
                href: '/dashboard/analytics',
                label: 'Analytics',
                icon: BarChart3,
                show: (c) => c.teach || c.can('reports.view'),
            },
        ],
    },
    {
        label: 'Organisation',
        items: [
            {
                href: '/dashboard/organization',
                label: 'Organisation',
                icon: Building2,
                show: (c) => organisationCapabilities.some(c.can),
            },
            { href: '/dashboard/site', label: 'Portal', icon: LayoutTemplate, show: (c) => c.can('portal.manage') },
            {
                href: '/dashboard/automations',
                label: 'Automations',
                icon: Workflow,
                show: (c) => c.can('automations.manage'),
            },
            { href: '/dashboard/badges', label: 'Badges', icon: Award, show: (c) => c.can('badges.manage') },
            {
                href: '/dashboard/competencies',
                label: 'Competencies',
                icon: Network,
                show: (c) => c.can('competencies.manage'),
            },
            { href: '/dashboard/commerce', label: 'Commerce', icon: Store, show: (c) => c.can('billing.manage') },
            {
                href: '/dashboard/developer',
                label: 'Developer',
                icon: KeyRound,
                show: (c) => c.can('developer.manage'),
            },
        ],
    },
    {
        label: 'Account',
        items: [
            { href: '/dashboard/admin', label: 'Site admin', icon: ShieldCheck, show: (c) => c.admin },
            { href: '/dashboard/billing', label: 'Billing', icon: CreditCard },
            { href: '/dashboard/settings', label: 'Settings', icon: Settings },
        ],
    },
];

function isActive(url: string, item: NavItem) {
    const path = url.split('?')[0];
    return item.exact ? path === item.href : path === item.href || path.startsWith(`${item.href}/`);
}

function Nav({ onNavigate }: { onNavigate?: () => void }) {
    const { props, url } = usePage<SharedProps>();
    const user = props.auth.user;
    const admin = user?.role === 'admin';
    const ctx: NavContext = {
        teach: user?.role === 'instructor' || admin || props.organizations.some((o) => o.role !== 'member'),
        admin,
        can: (capability) => admin || props.organizations.some((o) => o.capabilities?.includes(capability)),
    };

    return (
        <nav aria-label="Dashboard" className="flex flex-col gap-5">
            {groups.map((group) => {
                const items = group.items.filter((item) => !item.show || item.show(ctx));
                if (items.length === 0) return null;
                return (
                    <div key={group.label}>
                        <div className="mb-1 px-3 text-xs font-medium tracking-wide text-slate-400 uppercase">
                            {group.label}
                        </div>
                        <ul className="flex flex-col gap-0.5">
                            {items.map((item) => {
                                const active = isActive(url, item);
                                return (
                                    <li key={item.href}>
                                        <Link
                                            href={item.href}
                                            onClick={onNavigate}
                                            aria-current={active ? 'page' : undefined}
                                            className={cn(
                                                'flex items-center gap-3 rounded-md px-3 py-2 text-sm font-medium text-slate-300 transition-colors hover:bg-white/10 hover:text-white',
                                                active && 'bg-white/10 text-white ring-1 ring-white/10',
                                            )}
                                        >
                                            <item.icon
                                                className={cn('h-4 w-4', active && 'text-gold')}
                                                aria-hidden="true"
                                            />
                                            <span className="flex-1">{item.label}</span>
                                            {item.href === '/dashboard/notifications' &&
                                            props.unread_notifications > 0 ? (
                                                <span className="rounded-full bg-gold px-1.5 text-xs font-semibold text-navy">
                                                    {props.unread_notifications}
                                                </span>
                                            ) : null}
                                        </Link>
                                    </li>
                                );
                            })}
                        </ul>
                    </div>
                );
            })}
        </nav>
    );
}

export default function AppLayout({
    title,
    children,
    wide = false,
}: {
    title?: string;
    children: ReactNode;
    wide?: boolean;
}) {
    const { auth } = usePage<SharedProps>().props;
    const [open, setOpen] = useState(false);

    return (
        <div className="min-h-screen lg:grid lg:grid-cols-[16rem_1fr]">
            {title ? <Head title={title} /> : null}
            <a
                href="#main"
                className="sr-only focus:not-sr-only focus:absolute focus:top-2 focus:left-2 focus:z-50 focus:rounded focus:bg-card focus:px-3 focus:py-2"
            >
                Skip to content
            </a>
            <aside className="hidden flex-col gap-6 bg-navy px-3 py-5 lg:sticky lg:top-0 lg:flex lg:h-screen lg:overflow-y-auto">
                <div className="px-3">
                    <Logo onNavy />
                </div>
                <Nav />
                <UserCard />
            </aside>

            <div className="flex min-w-0 flex-col">
                <header className="flex h-14 items-center justify-between border-b bg-navy px-4 lg:hidden">
                    <Logo onNavy />
                    <button
                        type="button"
                        onClick={() => setOpen(true)}
                        className="rounded p-2 text-white"
                        aria-label="Open navigation"
                        aria-expanded={open}
                    >
                        <Menu className="h-5 w-5" />
                    </button>
                </header>
                {open ? (
                    <div
                        className="fixed inset-0 z-40 lg:hidden"
                        role="dialog"
                        aria-modal="true"
                        aria-label="Navigation"
                    >
                        <div className="absolute inset-0 bg-black/50" onClick={() => setOpen(false)} />
                        <div className="absolute inset-y-0 left-0 flex w-72 flex-col gap-6 overflow-y-auto bg-navy px-3 py-5">
                            <div className="flex items-center justify-between px-3">
                                <Logo onNavy />
                                <button
                                    type="button"
                                    onClick={() => setOpen(false)}
                                    className="text-white"
                                    aria-label="Close navigation"
                                >
                                    <X className="h-5 w-5" />
                                </button>
                            </div>
                            <Nav onNavigate={() => setOpen(false)} />
                            <UserCard />
                        </div>
                    </div>
                ) : null}
                <main
                    id="main"
                    className={cn('w-full flex-1 px-4 py-6 sm:px-6 lg:px-8 lg:py-8', !wide && 'mx-auto max-w-6xl')}
                >
                    <FlashMessage />
                    {auth.user ? children : null}
                </main>
            </div>
        </div>
    );
}

function UserCard() {
    const { auth } = usePage<SharedProps>().props;
    if (!auth.user) return null;

    return (
        <div className="mt-auto flex items-center gap-3 rounded-md border border-white/10 px-3 py-2 text-sm text-slate-200">
            <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-gold font-semibold text-navy">
                {auth.user.name.slice(0, 1).toUpperCase()}
            </div>
            <div className="min-w-0 flex-1">
                <div className="truncate font-medium text-white">{auth.user.name}</div>
                <div className="truncate text-xs text-slate-400">{auth.user.email}</div>
            </div>
            <button
                type="button"
                onClick={() => router.post('/logout')}
                className="rounded p-1 text-slate-300 hover:bg-white/10 hover:text-white"
                aria-label="Log out"
                title="Log out"
            >
                <LogOut className="h-4 w-4" />
            </button>
        </div>
    );
}
