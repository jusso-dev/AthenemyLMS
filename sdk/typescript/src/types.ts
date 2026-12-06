// Mirrors `components.schemas` in /api/v1/openapi.json (src/support/developer/openapi.rs).

export type Scope =
    | 'courses:read'
    | 'enrollments:read'
    | 'enrollments:write'
    | 'progress:read'
    | 'certificates:read'
    | 'webhooks:write'
    | 'portal:read';

export type EventType =
    | 'enrollment.created'
    | 'lesson.completed'
    | 'course.completed'
    | 'assessment.submitted'
    | 'assessment.graded'
    | 'certificate.issued'
    | 'payment.succeeded'
    | 'payment.refunded'
    | 'member.joined'
    | 'learner.inactive'
    | 'enrollment.due_soon';

export interface PageInfo {
    has_more: boolean;
    next_cursor: string | null;
}

export interface Page<T> {
    data: T[];
    page_info: PageInfo;
}

export interface PageParams {
    limit?: number;
    cursor?: string;
}

export interface Me {
    api_key: { id: number; scopes: Scope[] };
    organization: { id: number; name: string; slug: string; support_email: string | null };
}

export type CourseStatus = 'draft' | 'published' | 'archived';

export interface Course {
    id: number;
    title: string;
    slug: string;
    subtitle: string | null;
    status: CourseStatus;
    visibility: 'public' | 'organization' | 'hidden';
    price_cents: number;
    currency: string;
    level: string;
    duration_minutes: number;
    required_for_members: boolean;
    published_at: string | null;
    updated_at: string;
}

export interface CourseDetail extends Course {
    sections: {
        id: number;
        title: string;
        position: number;
        lessons: { id: number; title: string; slug: string; position: number }[];
    }[];
}

export interface UserRef {
    id: number;
    name: string;
    email: string;
}

export interface CourseRef {
    id: number;
    title: string;
    slug: string;
}

export type EnrollmentStatus = 'active' | 'completed' | 'suspended' | 'refunded' | 'cancelled';

export interface Enrollment {
    id: number;
    user: UserRef;
    course: CourseRef;
    status: EnrollmentStatus;
    method: string;
    due_at: string | null;
    completed_at: string | null;
    created_at: string;
}

export type EnrollmentInput = { course_id: number } & (
    | { user_id: number; email?: never }
    | { email: string; user_id?: never }
);

export interface Progress {
    user_id: number;
    course_id: number;
    enrollment_status: EnrollmentStatus;
    lessons_total: number;
    lessons_completed: number;
    percent_complete: number;
    completed_at: string | null;
    lessons: { lesson_id: number; title: string; completed_at: string | null; last_seen_at: string | null }[];
}

export interface Certificate {
    id: number;
    certificate_number: string;
    user: UserRef;
    course: CourseRef;
    issued_at: string;
    revoked_at: string | null;
    valid: boolean;
}

export interface Portal {
    status: string;
    logo_url: string | null;
    primary_color: string;
    accent_color: string;
    custom_domain: string | null;
    nav_links: unknown[];
    footer_links: unknown[];
    published_at: string | null;
    pages: { slug: string; type: string; title: string; published_at: string | null }[];
    courses: Course[];
}

export interface WebhookEndpoint {
    id: number;
    url: string;
    description: string | null;
    event_types: EventType[];
    active: boolean;
    secret_hint: string | null;
    last_delivery_at: string | null;
    created_at: string;
}

export interface WebhookEndpointWithSecret extends WebhookEndpoint {
    signing_secret: string;
}

export interface WebhookEndpointInput {
    url: string;
    description?: string;
    event_types?: EventType[];
    active?: boolean;
}

export interface WebhookEvent<T = Record<string, unknown>> {
    id: string;
    type: EventType | 'endpoint.test';
    api_version: string;
    created_at: string;
    organization_id: number;
    data: T;
}
