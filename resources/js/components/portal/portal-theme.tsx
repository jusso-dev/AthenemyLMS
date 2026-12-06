import type { CSSProperties, ReactNode } from 'react';

import { cn } from '@/lib/utils';

import type { PortalTheme } from './types';

const fonts: Record<string, string> = {
    sans: 'ui-sans-serif, system-ui, sans-serif',
    serif: 'ui-serif, Georgia, Cambria, serif',
    mono: 'ui-monospace, SFMono-Regular, Menlo, monospace',
    rounded: '"SF Pro Rounded", ui-rounded, "Nunito", system-ui, sans-serif',
};

const radii: Record<string, string> = { rounded: '0.5rem', pill: '999px', square: '0' };

function safeColor(value: string | undefined, fallback: string) {
    return value && /^#[0-9a-fA-F]{6}$/.test(value) ? value : fallback;
}

/** Applies a portal's brand as CSS variables scoped to the portal subtree. */
export function PortalThemeScope({
    theme,
    className,
    children,
}: {
    theme: PortalTheme;
    className?: string;
    children: ReactNode;
}) {
    const style = {
        '--portal-primary': safeColor(theme.primary_color, '#071A3D'),
        '--portal-accent': safeColor(theme.accent_color, '#D4AF37'),
        '--portal-radius': radii[theme.button_style] ?? radii.rounded,
        '--primary': safeColor(theme.primary_color, '#071A3D'),
        '--ring': safeColor(theme.accent_color, '#D4AF37'),
        fontFamily: fonts[theme.font_family] ?? fonts.sans,
    } as CSSProperties;

    return (
        <div
            style={style}
            className={cn(theme.theme_mode === 'dark' && 'dark', 'bg-background text-foreground', className)}
        >
            {children}
        </div>
    );
}

export function portalButton(variant: 'primary' | 'accent' | 'outline' = 'primary') {
    const base =
        'inline-flex items-center justify-center gap-2 rounded-[var(--portal-radius)] px-5 py-2.5 text-sm font-semibold transition focus-visible:ring-2 focus-visible:ring-[var(--portal-accent)] focus-visible:ring-offset-2 focus-visible:outline-none';
    const variants = {
        primary: 'bg-[var(--portal-primary)] text-white hover:brightness-110',
        accent: 'bg-[var(--portal-accent)] text-[var(--portal-primary)] hover:brightness-95',
        outline: 'border border-current hover:bg-black/5 dark:hover:bg-white/10',
    };

    return cn(base, variants[variant]);
}
