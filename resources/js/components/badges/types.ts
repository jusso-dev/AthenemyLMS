export type AwardState = 'valid' | 'expired' | 'revoked';

export interface AwardSummary {
    uuid: string;
    badge_name: string;
    badge_description: string;
    badge_uuid: string;
    image_url: string;
    issuer: string;
    course: string | null;
    method: 'auto' | 'manual';
    issued_at: string;
    expires_at: string | null;
    state: AwardState;
    public_url: string;
}

export interface PlanSummary {
    id: number;
    name: string;
    status: PlanStatus;
    due_at: string | null;
    proficient: number;
    total: number;
}

export type PlanStatus = 'draft' | 'in_review' | 'active' | 'complete';

export interface Choice {
    id: number;
    label: string;
}

export type Criterion =
    | { type: 'course_completion'; course_id: number }
    | { type: 'courses_completed'; course_ids: number[]; count: number }
    | { type: 'assessment_passed'; assessment_id: number; min_score: number | null }
    | { type: 'competency_proficient'; competency_id: number }
    | { type: 'manual'; roles: string[] }
    | { type: 'cohort_member'; cohort_id: number };

export interface CriteriaOptions {
    courses: Choice[];
    assessments: Choice[];
    competencies: Choice[];
    cohorts: Choice[];
    roles: string[];
}

export interface BadgeClass {
    id: number;
    uuid: string;
    organization_id: number | null;
    course_id: number | null;
    name: string;
    description: string;
    criteria_narrative: string | null;
    criteria: Criterion[];
    aggregation: 'all' | 'any';
    image_type: string | null;
    expiry_days: number | null;
    status: 'draft' | 'active' | 'archived';
}

export interface BadgeRow {
    id: number;
    uuid: string;
    name: string;
    description: string;
    status: 'draft' | 'active' | 'archived';
    course_id: number | null;
    course_title: string | null;
    expiry_days: number | null;
    awarded: number;
}
