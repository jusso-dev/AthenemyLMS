import { Head, Link, usePage } from '@inertiajs/react';
import { Menu, X } from 'lucide-react';
import { useState, type ReactNode } from 'react';

import { FlashMessage } from '@/components/flash';
import { Logo } from '@/components/logo';
import { LinkButton } from '@/components/ui/button';
import { useDocumentLocale, useT } from '@/i18n';
import type { SharedProps } from '@/types';

export default function PublicLayout({ title, children }: { title?: string; children: ReactNode }) {
    const { auth } = usePage<SharedProps>().props;
    const t = useT();
    const [open, setOpen] = useState(false);
    useDocumentLocale();
    const pages = [
        { href: '/courses', label: t('public.courses') },
        { href: '/pricing', label: t('public.pricing') },
        { href: '/about', label: t('public.about') },
    ];

    return (
        <div className="flex min-h-screen flex-col">
            {title ? <Head title={title} /> : null}
            <a
                href="#main"
                className="sr-only focus:not-sr-only focus:absolute focus:top-2 focus:left-2 focus:z-50 focus:rounded focus:bg-card focus:px-3 focus:py-2"
            >
                {t('common.skip_to_content')}
            </a>
            <header className="sticky top-0 z-30 border-b bg-background/90 backdrop-blur">
                <div className="mx-auto flex h-16 max-w-6xl items-center justify-between gap-2 px-4 sm:px-6">
                    <Logo className="min-w-0" />
                    <nav aria-label={t('public.nav_label')} className="flex items-center gap-1 text-sm sm:gap-5">
                        {pages.map((page) => (
                            <Link
                                key={page.href}
                                href={page.href}
                                className="hidden rounded px-2 py-1 whitespace-nowrap text-foreground/80 hover:text-foreground md:inline"
                            >
                                {page.label}
                            </Link>
                        ))}
                        {auth.user ? (
                            <LinkButton href="/dashboard" size="sm">
                                {t('public.dashboard')}
                            </LinkButton>
                        ) : (
                            <>
                                <Link
                                    href="/login"
                                    className="rounded px-1.5 py-2 whitespace-nowrap text-foreground/80 hover:text-foreground sm:px-2"
                                >
                                    {t('auth.login.submit')}
                                </Link>
                                <LinkButton href="/register" size="sm">
                                    {t('public.get_started')}
                                </LinkButton>
                            </>
                        )}
                        <button
                            type="button"
                            onClick={() => setOpen((value) => !value)}
                            className="-mr-1.5 rounded-md p-1.5 text-foreground hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none md:hidden"
                            aria-label={open ? t('nav.close') : t('nav.open')}
                            aria-expanded={open}
                            aria-controls="public-menu"
                        >
                            {open ? <X className="h-5 w-5" /> : <Menu className="h-5 w-5" />}
                        </button>
                    </nav>
                </div>
                {open ? (
                    <nav id="public-menu" aria-label={t('public.nav_label')} className="border-t md:hidden">
                        <ul className="mx-auto flex max-w-6xl flex-col px-4 py-2">
                            {pages.map((page) => (
                                <li key={page.href}>
                                    <Link
                                        href={page.href}
                                        onClick={() => setOpen(false)}
                                        className="block border-b py-3 text-[0.9375rem] last:border-b-0"
                                    >
                                        {page.label}
                                    </Link>
                                </li>
                            ))}
                        </ul>
                    </nav>
                ) : null}
            </header>
            <main id="main" className="flex-1">
                <div className="mx-auto max-w-6xl px-4 sm:px-6 [&:has(>*)]:pt-6">
                    <FlashMessage />
                </div>
                {children}
            </main>
            <footer className="border-t">
                <div className="mx-auto flex max-w-6xl flex-col gap-3 px-4 py-10 text-sm text-muted-foreground sm:flex-row sm:items-center sm:justify-between sm:px-6">
                    <span>{t('public.footer', { year: new Date().getFullYear() })}</span>
                    <span className="flex gap-5 [&_a:hover]:text-foreground">
                        <Link href="/courses">{t('public.catalogue')}</Link>
                        <Link href="/certificates/verify">{t('public.verify')}</Link>
                    </span>
                </div>
            </footer>
        </div>
    );
}
