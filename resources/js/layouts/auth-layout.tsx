import { Head } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { FlashMessage } from '@/components/flash';
import { Logo } from '@/components/logo';
import { useDocumentLocale, useT } from '@/i18n';

export default function AuthLayout({
    title,
    description,
    children,
}: {
    title: string;
    description?: string;
    children: ReactNode;
}) {
    const t = useT();
    useDocumentLocale();

    return (
        <div className="grid min-h-screen lg:grid-cols-[minmax(0,5fr)_minmax(0,7fr)]">
            <Head title={title} />
            <div className="hidden flex-col justify-between bg-navy p-12 text-navy-foreground lg:flex">
                <Logo onNavy />
                <blockquote className="max-w-md border-l border-gold pl-6 font-serif text-[1.75rem] leading-snug">
                    {t('auth.layout.quote')}
                </blockquote>
                <p className="text-sm text-navy-foreground/70">{t('auth.layout.tagline')}</p>
            </div>
            <main id="main" className="flex items-center justify-center px-4 py-12 sm:px-8">
                <div className="w-full max-w-sm">
                    <div className="mb-8 lg:hidden">
                        <Logo />
                    </div>
                    <h1 className="font-serif text-[2rem] leading-tight font-medium">{title}</h1>
                    {description ? <p className="mt-1 text-sm text-muted-foreground">{description}</p> : null}
                    <div className="mt-6">
                        <FlashMessage />
                        {children}
                    </div>
                </div>
            </main>
        </div>
    );
}
