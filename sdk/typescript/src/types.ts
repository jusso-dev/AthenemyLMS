// Public SDK types. Resource shapes come from `generated.ts` (built from the OpenAPI spec by
// `npm run sdk:generate`); this file only adds ergonomic helpers on top of them.
import type * as Api from './generated.js';

export type {
    AnalyticsTotals,
    Assessment,
    AssessmentDetail,
    BadgeAward,
    Category,
    Certificate,
    Cohort,
    Course,
    CourseAnalytics,
    CourseDetail,
    CompetencyFramework,
    Enrollment,
    EventType,
    Invitation,
    InvitationInput,
    LearningPlan,
    LiveSession,
    Me,
    Member,
    MemberRoleInput,
    OperationId,
    OrganizationAnalytics,
    PageInfo,
    Portal,
    Progress,
    Revenue,
    Scope,
    Submission,
    WebhookEndpoint,
    WebhookEndpointInput,
    WebhookEndpointWithSecret,
} from './generated.js';

export type CourseStatus = Api.Course['status'];
export type EnrollmentStatus = Api.Enrollment['status'];
export type OrganizationRole = Api.Member['role'];
export type UserRef = Api.Enrollment['user'];
export type CourseRef = Api.Enrollment['course'];

export interface Page<T> {
    data: T[];
    page_info: Api.PageInfo;
}

export interface PageParams {
    limit?: number;
    cursor?: string;
}

/** `course_id` plus exactly one of `user_id` or `email`. */
export type EnrollmentInput = { course_id: number } & (
    | { user_id: number; email?: never }
    | { email: string; user_id?: never }
);

export interface WebhookEvent<T = Record<string, unknown>> {
    id: string;
    type: Api.EventType | 'endpoint.test';
    api_version: string;
    created_at: string;
    organization_id: number;
    data: T;
}
