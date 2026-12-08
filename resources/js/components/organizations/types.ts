export type OrgRole = 'owner' | 'admin' | 'instructor' | 'member';

export interface Organization {
    id: number;
    name: string;
    slug: string;
    support_email: string | null;
    default_locale?: string | null;
    created_at: string;
}

export interface CustomRole {
    id: number;
    name: string;
    description: string | null;
    capabilities: string[];
}

export const orgRoles: { value: OrgRole; label: string }[] = [
    { value: 'owner', label: 'Owner' },
    { value: 'admin', label: 'Admin' },
    { value: 'instructor', label: 'Instructor' },
    { value: 'member', label: 'Member' },
];
