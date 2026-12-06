import { Head, Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { FlashMessage } from '@/components/flash';
import { Logo } from '@/components/logo';
import { LinkButton } from '@/components/ui/button';
import type { SharedProps } from '@/types';

export default function PublicLayout({ title, children }: { title?: string; children: ReactNode }) {
    const { auth } = usePage<SharedProps>().props;

    return (
        <div className="flex min-h-screen flex-col">
            {title ? <Head title={title} /> : null}
            <a
                href="#main"
                className="sr-only focus:not-sr-only focus:absolute focus:top-2 focus:left-2 focus:z-50 focus:rounded focus:bg-card focus:px-3 focus:py-2"
            >
                Skip to content
            </a>
            <header className="border-b bg-card/80 backdrop-blur">
                <div className="mx-auto flex h-16 max-w-6xl items-center justify-between gap-4 px-4 sm:px-6">
                    <Logo />
                    <nav aria-label="Main" className="flex items-center gap-1 text-sm sm:gap-4">
                        <Link href="/courses" className="rounded px-2 py-1 hover:text-primary">
                            Courses
                        </Link>
                        <Link href="/pricing" className="hidden rounded px-2 py-1 hover:text-primary sm:inline">
                            Pricing
                        </Link>
                        <Link href="/about" className="hidden rounded px-2 py-1 hover:text-primary sm:inline">
                            About
                        </Link>
                        {auth.user ? (
                            <LinkButton href="/dashboard" size="sm">
                                Dashboard
                            </LinkButton>
                        ) : (
                            <>
                                <Link href="/login" className="rounded px-2 py-1 hover:text-primary">
                                    Log in
                                </Link>
                                <LinkButton href="/register" size="sm" variant="gold">
                                    Get started
                                </LinkButton>
                            </>
                        )}
                    </nav>
                </div>
            </header>
            <main id="main" className="flex-1">
                <div className="mx-auto max-w-6xl px-4 pt-4 sm:px-6">
                    <FlashMessage />
                </div>
                {children}
            </main>
            <footer className="border-t bg-card">
                <div className="mx-auto flex max-w-6xl flex-col gap-2 px-4 py-8 text-sm text-muted-foreground sm:flex-row sm:justify-between sm:px-6">
                    <span>© {new Date().getFullYear()} Athenemy. Wisdom, structured into courses.</span>
                    <span className="flex gap-4">
                        <Link href="/courses">Catalogue</Link>
                        <Link href="/certificates/verify">Verify a certificate</Link>
                    </span>
                </div>
            </footer>
        </div>
    );
}
