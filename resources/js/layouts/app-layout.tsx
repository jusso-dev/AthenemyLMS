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
    MessageSquare,
    Network,
    Settings,
    ShieldCheck,
    Store,
    Target,
    Workflow,
    X,
    type LucideIcon,
} from 'lucide-react';
import { useEffect, useRef, useState, type ReactNode } from 'react';

import { FlashMessage } from '@/components/flash';
import { Logo } from '@/components/logo';
import { MessageRealtime } from '@/components/messaging/realtime';
import { useDocumentLocale, useT } from '@/i18n';
import { cn } from '@/lib/utils';
import type { SharedProps } from '@/types';

interface NavItem {
    href: string;
    /** A catalog key under `nav.` */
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

const badges: Record<string, keyof Pick<SharedProps, 'unread_notifications' | 'unread_messages'>> = {
    '/dashboard/notifications': 'unread_notifications',
    '/dashboard/messages': 'unread_messages',
};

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
        label: 'learn',
        items: [
            { href: '/dashboard', label: 'overview', icon: Home, exact: true },
            { href: '/dashboard/my-courses', label: 'my_courses', icon: GraduationCap },
            { href: '/dashboard/calendar', label: 'calendar', icon: CalendarDays },
            { href: '/dashboard/grades', label: 'grades', icon: ClipboardCheck },
            { href: '/dashboard/my-badges', label: 'my_badges', icon: Award },
            { href: '/dashboard/learning-plans', label: 'learning_plans', icon: Target, exact: true },
            { href: '/dashboard/messages', label: 'messages', icon: MessageSquare },
            { href: '/dashboard/notifications', label: 'notifications', icon: Bell },
        ],
    },
    {
        label: 'teach',
        items: [
            { href: '/dashboard/courses', label: 'manage_courses', icon: BookOpen, show: (c) => c.teach },
            { href: '/dashboard/library', label: 'course_library', icon: LibraryBig, show: (c) => c.teach },
            {
                href: '/dashboard/analytics',
                label: 'analytics',
                icon: BarChart3,
                show: (c) => c.teach || c.can('reports.view'),
            },
        ],
    },
    {
        label: 'organisation',
        items: [
            {
                href: '/dashboard/organization',
                label: 'organisation',
                icon: Building2,
                show: (c) => organisationCapabilities.some(c.can),
            },
            { href: '/dashboard/site', label: 'portal', icon: LayoutTemplate, show: (c) => c.can('portal.manage') },
            {
                href: '/dashboard/automations',
                label: 'automations',
                icon: Workflow,
                show: (c) => c.can('automations.manage'),
            },
            { href: '/dashboard/badges', label: 'badges', icon: Award, show: (c) => c.can('badges.manage') },
            {
                href: '/dashboard/competencies',
                label: 'competencies',
                icon: Network,
                show: (c) => c.can('competencies.manage'),
            },
            { href: '/dashboard/commerce', label: 'commerce', icon: Store, show: (c) => c.can('billing.manage') },
            {
                href: '/dashboard/developer',
                label: 'developer',
                icon: KeyRound,
                show: (c) => c.can('developer.manage'),
            },
        ],
    },
    {
        label: 'account',
        items: [
            { href: '/dashboard/admin', label: 'site_admin', icon: ShieldCheck, show: (c) => c.admin },
            { href: '/dashboard/billing', label: 'billing', icon: CreditCard },
            { href: '/dashboard/settings', label: 'settings', icon: Settings },
        ],
    },
];

function isActive(url: string, item: NavItem) {
    const path = url.split('?')[0];
    return item.exact ? path === item.href : path === item.href || path.startsWith(`${item.href}/`);
}

function Nav({ onNavigate }: { onNavigate?: () => void }) {
    const { props, url } = usePage<SharedProps>();
    const t = useT();
    const user = props.auth.user;
    const admin = user?.role === 'admin';
    const ctx: NavContext = {
        teach: user?.role === 'instructor' || admin || props.organizations.some((o) => o.role !== 'member'),
        admin,
        can: (capability) => admin || props.organizations.some((o) => o.capabilities?.includes(capability)),
    };

    return (
        <nav aria-label={t('nav.label')} className="flex flex-col gap-6">
            {groups.map((group) => {
                const items = group.items.filter((item) => !item.show || item.show(ctx));
                if (items.length === 0) return null;
                return (
                    <div key={group.label}>
                        <div className="mb-1.5 px-3 text-xs font-medium text-muted-foreground">
                            {t(`nav.groups.${group.label}`)}
                        </div>
                        <ul className="flex flex-col gap-0.5">
                            {items.map((item) => {
                                const active = isActive(url, item);
                                const badge = badges[item.href] ? props[badges[item.href]] : 0;
                                return (
                                    <li key={item.href}>
                                        <Link
                                            href={item.href}
                                            onClick={onNavigate}
                                            aria-current={active ? 'page' : undefined}
                                            className={cn(
                                                'relative flex items-center gap-3 rounded-md px-3 py-2.5 text-[0.9375rem] lg:py-1.5 lg:text-sm text-foreground/75 transition-colors duration-150 hover:bg-muted hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none',
                                                active &&
                                                    'bg-card font-medium text-foreground shadow-[0_0_0_1px_var(--border)] before:absolute before:top-1.5 before:bottom-1.5 before:-left-3 before:w-0.5 before:rounded-full before:bg-gold',
                                            )}
                                        >
                                            <item.icon
                                                className={cn(
                                                    'h-4 w-4 text-muted-foreground',
                                                    active && 'text-foreground',
                                                )}
                                                aria-hidden="true"
                                            />
                                            <span className="flex-1">{t(`nav.items.${item.label}`)}</span>
                                            {badge > 0 ? (
                                                <span
                                                    className="min-w-5 rounded-full bg-navy px-1.5 text-center text-[0.6875rem] leading-5 font-medium text-navy-foreground tabular-nums"
                                                    aria-label={t('nav.unread', { count: badge })}
                                                >
                                                    {badge}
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
    fastPoll = false,
}: {
    title?: string;
    children: ReactNode;
    wide?: boolean;
    /** Poll for new messages every few seconds (an open conversation) instead of every half-minute. */
    fastPoll?: boolean;
}) {
    const { props, url } = usePage<SharedProps>();
    const { auth } = props;
    const [open, setOpen] = useState(false);
    const closeButton = useRef<HTMLButtonElement>(null);
    const t = useT();
    useDocumentLocale();

    useEffect(() => setOpen(false), [url]);

    useEffect(() => {
        if (!open) return;
        closeButton.current?.focus();
        const previous = document.body.style.overflow;
        document.body.style.overflow = 'hidden';
        const onKey = (event: KeyboardEvent) => event.key === 'Escape' && setOpen(false);
        window.addEventListener('keydown', onKey);
        return () => {
            document.body.style.overflow = previous;
            window.removeEventListener('keydown', onKey);
        };
    }, [open]);

    return (
        <div className="min-h-screen lg:grid lg:grid-cols-[15.5rem_1fr]">
            {title ? <Head title={title} /> : null}
            <a
                href="#main"
                className="sr-only focus:not-sr-only focus:absolute focus:top-2 focus:left-2 focus:z-50 focus:rounded focus:bg-card focus:px-3 focus:py-2"
            >
                {t('common.skip_to_content')}
            </a>
            <MessageRealtime poll={fastPoll} />
            <aside className="hidden flex-col gap-7 border-r bg-paper-2 px-3 py-5 lg:sticky lg:top-0 lg:flex lg:h-screen lg:overflow-y-auto">
                <div className="px-3">
                    <Logo />
                </div>
                <Nav />
                <UserCard />
            </aside>

            <div className="flex min-w-0 flex-col">
                <header className="sticky top-0 z-30 flex h-14 items-center justify-between border-b bg-background/95 px-4 backdrop-blur lg:hidden">
                    <Logo />
                    <button
                        type="button"
                        onClick={() => setOpen(true)}
                        className="-mr-2 rounded-md p-2.5 text-foreground hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
                        aria-label={t('nav.open')}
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
                        aria-label={t('nav.label')}
                    >
                        <div className="absolute inset-0 bg-navy/40" onClick={() => setOpen(false)} />
                        <div className="absolute inset-y-0 left-0 flex w-80 max-w-[86vw] flex-col gap-6 overflow-y-auto overscroll-contain border-r bg-paper-2 px-3 pt-3 pb-[max(1.25rem,env(safe-area-inset-bottom))]">
                            <div className="flex h-11 items-center justify-between pl-3">
                                <Logo />
                                <button
                                    ref={closeButton}
                                    type="button"
                                    onClick={() => setOpen(false)}
                                    className="rounded-md p-2.5 text-foreground hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
                                    aria-label={t('nav.close')}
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
                    className={cn(
                        'w-full flex-1 px-4 pt-6 pb-[max(2rem,env(safe-area-inset-bottom))] sm:px-8 sm:pt-8 lg:px-12 lg:py-12',
                        !wide && 'mx-auto max-w-6xl',
                    )}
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
    const t = useT();
    if (!auth.user) return null;

    return (
        <div className="mt-auto flex items-center gap-3 border-t px-3 pt-4 text-sm">
            <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-navy font-serif text-sm text-navy-foreground">
                {auth.user.name.slice(0, 1).toUpperCase()}
            </div>
            <div className="min-w-0 flex-1">
                <div className="truncate font-medium">{auth.user.name}</div>
                <div className="truncate text-xs text-muted-foreground">{auth.user.email}</div>
            </div>
            <button
                type="button"
                onClick={() => router.post('/logout')}
                className="rounded-md p-2.5 text-muted-foreground hover:bg-muted hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none lg:p-1.5"
                aria-label={t('nav.log_out')}
                title={t('nav.log_out')}
            >
                <LogOut className="h-4 w-4" />
            </button>
        </div>
    );
}
