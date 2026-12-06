import { Head, Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { FlashMessage } from '@/components/flash';
import { Logo } from '@/components/logo';
import { LinkButton } from '@/components/ui/button';
import { useDocumentLocale, useT } from '@/i18n';
import type { SharedProps } from '@/types';

export default function PublicLayout({ title, children }: { title?: string; children: ReactNode }) {
    const { auth } = usePage<SharedProps>().props;
    const t = useT();
    useDocumentLocale();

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
                <div className="mx-auto flex h-16 max-w-6xl items-center justify-between gap-4 px-4 sm:px-6">
                    <Logo />
                    <nav aria-label={t('public.nav_label')} className="flex items-center gap-1 text-sm sm:gap-5">
                        <Link href="/courses" className="rounded px-2 py-1 text-foreground/80 hover:text-foreground">
                            {t('public.courses')}
                        </Link>
                        <Link
                            href="/pricing"
                            className="hidden rounded px-2 py-1 text-foreground/80 hover:text-foreground sm:inline"
                        >
                            {t('public.pricing')}
                        </Link>
                        <Link
                            href="/about"
                            className="hidden rounded px-2 py-1 text-foreground/80 hover:text-foreground sm:inline"
                        >
                            {t('public.about')}
                        </Link>
                        {auth.user ? (
                            <LinkButton href="/dashboard" size="sm">
                                {t('public.dashboard')}
                            </LinkButton>
                        ) : (
                            <>
                                <Link
                                    href="/login"
                                    className="rounded px-2 py-1 text-foreground/80 hover:text-foreground"
                                >
                                    {t('auth.login.submit')}
                                </Link>
                                <LinkButton href="/register" size="sm">
                                    {t('public.get_started')}
                                </LinkButton>
                            </>
                        )}
                    </nav>
                </div>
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
