export type Role = 'student' | 'instructor' | 'admin';

export interface AuthUser {
    id: number;
    name: string;
    email: string;
    role: Role;
    image_url: string | null;
    email_verified_at: string | null;
    locale: string | null;
}

export interface OrganizationSummary {
    id: number;
    name: string;
    slug: string;
    role: 'owner' | 'admin' | 'instructor' | 'member';
    capabilities: string[];
}

export interface RealtimeConfig {
    key: string;
    host: string;
    port: number;
    scheme: 'http' | 'https';
}

export interface LocaleOption {
    code: string;
    label: string;
    dir: 'ltr' | 'rtl';
    machine_translated: boolean;
}

export interface SharedProps {
    name: string;
    auth: { user: AuthUser | null };
    organizations: OrganizationSummary[];
    unread_notifications: number;
    unread_messages: number;
    locale: string;
    dir: 'ltr' | 'rtl';
    locales: LocaleOption[];
    realtime: RealtimeConfig | null;
    status: string | null;
    errors: Record<string, string>;
    [key: string]: unknown;
}

export interface Paginated<T> {
    data: T[];
    current_page: number;
    last_page: number;
    per_page: number;
    total: number;
}
