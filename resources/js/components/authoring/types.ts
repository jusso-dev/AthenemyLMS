export type CourseStatus = 'draft' | 'published' | 'archived';
export type CourseVisibility = 'public' | 'organization' | 'hidden';

export interface Course {
    id: number;
    instructor_id: number;
    organization_id: number | null;
    category_id: number | null;
    title: string;
    short_name: string | null;
    slug: string;
    subtitle: string | null;
    description: string | null;
    thumbnail_url: string | null;
    price_cents: number;
    currency: string;
    status: CourseStatus;
    visibility: CourseVisibility;
    format: string;
    certificates_enabled: boolean;
    completion_tracking: boolean;
    level: string;
    duration_minutes: number;
    starts_at: string | null;
    ends_at: string | null;
    self_enrollment: boolean;
    published_at: string | null;
    archived_at: string | null;
    source_template_id: string | null;
    source_template_version: number | null;
    required_for_members?: boolean;
    auto_enroll_members?: boolean;
    auto_enroll_future_members?: boolean;
    required_due_days?: number | null;
    target_roles?: string[];
    target_cohort_ids?: number[];
    updated_at: string;
}

export interface OrganizationOption {
    id: number;
    name: string;
}

export interface CategoryOption {
    id: number;
    name: string;
    organization_id: number | null;
}

export interface ReadinessCheck {
    id: string;
    label: string;
    status: 'complete' | 'warning' | 'blocked';
    message: string;
}

export interface Readiness {
    checks: ReadinessCheck[];
    score: number;
    can_publish: boolean;
}

export interface PaginationLink {
    url: string | null;
    label: string;
    active: boolean;
}

export interface Page<T> {
    data: T[];
    current_page: number;
    last_page: number;
    total: number;
    links: PaginationLink[];
}
