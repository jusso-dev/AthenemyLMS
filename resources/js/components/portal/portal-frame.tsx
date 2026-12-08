import { Head, Link } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { portalHref } from './portal-blocks';
import { PortalThemeScope, portalButton } from './portal-theme';
import type { PortalOrganization, PortalTheme } from './types';

function NavLink({ href, label, organization }: { href: string; label: string; organization: PortalOrganization }) {
    const resolved = portalHref(href, organization);
    if (/^https?:\/\//i.test(resolved)) {
        return (
            <a
                href={resolved}
                className="rounded px-2 py-1 hover:text-[var(--portal-accent)]"
                rel="noopener noreferrer"
            >
                {label}
            </a>
        );
    }
    return (
        <Link href={resolved} className="rounded px-2 py-1 hover:text-[var(--portal-accent)]">
            {label}
        </Link>
    );
}

export function PortalFrame({
    organization,
    theme,
    title,
    description,
    signedIn,
    banner,
    children,
}: {
    organization: PortalOrganization;
    theme: PortalTheme;
    title: string;
    description?: string | null;
    signedIn: boolean;
    banner?: ReactNode;
    children: ReactNode;
}) {
    return (
        <PortalThemeScope theme={theme} className="flex min-h-screen flex-col">
            <Head title={`${title} · ${organization.name}`}>
                {description ? <meta name="description" content={description} /> : null}
            </Head>
            {banner}
            <a
                href="#portal-main"
                className="sr-only focus:not-sr-only focus:absolute focus:top-2 focus:left-2 focus:z-50 focus:rounded focus:bg-card focus:px-3 focus:py-2"
            >
                Skip to content
            </a>
            <header className="border-b bg-card/90 backdrop-blur">
                <div className="mx-auto flex min-h-16 max-w-6xl flex-wrap items-center justify-between gap-x-4 gap-y-2 px-4 py-3 sm:px-6">
                    <Link href={`/s/${organization.slug}`} className="flex min-w-0 items-center gap-2 font-semibold">
                        {theme.logo_url ? <img src={theme.logo_url} alt="" className="h-8 w-auto" /> : null}
                        <span>{organization.name}</span>
                    </Link>
                    <nav
                        aria-label={`${organization.name} navigation`}
                        className="flex flex-wrap items-center gap-1 text-sm sm:gap-3"
                    >
                        {(theme.nav_links ?? []).map((link, index) => (
                            <NavLink key={index} href={link.href} label={link.label} organization={organization} />
                        ))}
                        {signedIn ? (
                            <Link href="/dashboard" className={portalButton('primary')}>
                                Dashboard
                            </Link>
                        ) : (
                            <Link href="/login" className={portalButton('primary')}>
                                Sign in
                            </Link>
                        )}
                    </nav>
                </div>
            </header>
            <main id="portal-main" className="flex-1">
                {children}
            </main>
            <footer className="border-t bg-card">
                <div className="mx-auto flex max-w-6xl flex-col gap-3 px-4 py-8 text-sm text-muted-foreground sm:flex-row sm:justify-between sm:px-6">
                    <span>
                        © {organization.name}
                        {organization.support_email ? (
                            <>
                                {' · '}
                                <a href={`mailto:${organization.support_email}`} className="hover:underline">
                                    {organization.support_email}
                                </a>
                            </>
                        ) : null}
                    </span>
                    <span className="flex flex-wrap gap-4">
                        {(theme.footer_links ?? []).map((link, index) => (
                            <NavLink key={index} href={link.href} label={link.label} organization={organization} />
                        ))}
                        <span>Powered by Athenemy</span>
                    </span>
                </div>
            </footer>
        </PortalThemeScope>
    );
}
