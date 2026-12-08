import { usePage } from '@inertiajs/react';
import { useEffect } from 'react';

import en from './en.json';
import es from './es.json';

type Catalog = { [key: string]: string | Catalog };
type Replacements = Record<string, string | number>;

const catalogs: Record<string, Catalog> = { en, es };

function lookup(catalog: Catalog | undefined, key: string): string | undefined {
    let node: string | Catalog | undefined = catalog;
    for (const part of key.split('.')) {
        if (!node || typeof node === 'string') return undefined;
        node = node[part];
    }
    return typeof node === 'string' ? node : undefined;
}

function fill(text: string, replacements?: Replacements) {
    if (!replacements) return text;
    return text.replace(/\{(\w+)\}/g, (match, name: string) =>
        name in replacements ? String(replacements[name]) : match,
    );
}

/** The `ar` pseudo-locale wraps English in RTL marks so layout bugs and untranslated strings stand out. */
function pseudo(text: string) {
    return `‏[${text}]‏`;
}

export function translate(locale: string, key: string, replacements?: Replacements) {
    const text = lookup(catalogs[locale], key) ?? lookup(catalogs.en, key) ?? key;
    const filled = fill(text, replacements);
    return locale === 'ar' ? pseudo(filled) : filled;
}

export interface LocaleOption {
    code: string;
    label: string;
    dir: 'ltr' | 'rtl';
    machine_translated: boolean;
}

/** `t('dashboard.title')` in the signed-in user's (or browser's) language. */
export function useT() {
    const { locale = 'en' } = usePage<{ locale?: string }>().props;
    return Object.assign((key: string, replacements?: Replacements) => translate(locale, key, replacements), {
        locale,
    });
}

/** Keeps `<html lang dir>` in step with the current locale across client-side visits. */
export function useDocumentLocale() {
    const { locale = 'en', dir = 'ltr' } = usePage<{ locale?: string; dir?: string }>().props;
    useEffect(() => {
        document.documentElement.lang = locale;
        document.documentElement.dir = dir;
    }, [locale, dir]);
}
