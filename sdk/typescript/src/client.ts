import type {
    Assessment,
    AssessmentDetail,
    BadgeAward,
    Category,
    Certificate,
    Cohort,
    CompetencyFramework,
    Course,
    CourseAnalytics,
    CourseDetail,
    CourseStatus,
    Enrollment,
    EnrollmentInput,
    EnrollmentStatus,
    Invitation,
    InvitationInput,
    LearningPlan,
    LiveSession,
    Me,
    Member,
    MemberRoleInput,
    OrganizationAnalytics,
    OrganizationRole,
    Page,
    PageParams,
    Portal,
    Progress,
    Submission,
    WebhookEndpoint,
    WebhookEndpointInput,
    WebhookEndpointWithSecret,
} from './types.js';

export interface AthenemyOptions {
    apiKey: string;
    /** Defaults to http://localhost:8000/api/v1. Include the `/api/v1` suffix. */
    baseUrl?: string;
    fetch?: typeof fetch;
    /** Retries for 429 and 5xx responses on idempotent requests. Defaults to 2. */
    maxRetries?: number;
}

/** A failed API call, carrying the error envelope's fields. */
export class AthenemyError extends Error {
    constructor(
        readonly status: number,
        readonly code: string,
        message: string,
        readonly requestId: string | null,
        readonly fields?: Record<string, string[]>,
    ) {
        super(message);
        this.name = 'AthenemyError';
    }
}

type Query = { [key: string]: string | number | boolean | undefined | null } | object;

export class Athenemy {
    readonly me;
    readonly courses;
    readonly enrollments;
    readonly progress;
    readonly certificates;
    readonly portal;
    readonly members;
    readonly invitations;
    readonly assessments;
    readonly analytics;
    readonly cohorts;
    readonly liveSessions;
    readonly categories;
    readonly webhookEndpoints;
    readonly badges;
    readonly competencyFrameworks;
    readonly learningPlans;

    private readonly apiKey: string;
    private readonly baseUrl: string;
    private readonly fetchImpl: typeof fetch;
    private readonly maxRetries: number;

    constructor(options: AthenemyOptions) {
        if (!options.apiKey) throw new Error('An Athenemy API key is required.');
        this.apiKey = options.apiKey;
        this.baseUrl = (options.baseUrl ?? 'http://localhost:8000/api/v1').replace(/\/+$/, '');
        this.fetchImpl = options.fetch ?? globalThis.fetch.bind(globalThis);
        this.maxRetries = options.maxRetries ?? 2;

        this.me = {
            get: () => this.data<Me>('GET', '/me'),
        };
        this.courses = {
            list: (params: PageParams & { status?: CourseStatus } = {}) => this.paginate<Course>('/courses', params),
            page: (params: PageParams & { status?: CourseStatus } = {}) =>
                this.request<Page<Course>>('GET', '/courses', { query: params }),
            get: (id: number) => this.data<CourseDetail>('GET', `/courses/${id}`),
        };
        this.enrollments = {
            list: (params: PageParams & { user_id?: number; course_id?: number; status?: EnrollmentStatus } = {}) =>
                this.paginate<Enrollment>('/enrollments', params),
            create: (input: EnrollmentInput, options: { idempotencyKey?: string } = {}) =>
                this.data<Enrollment>('POST', '/enrollments', { body: input, idempotencyKey: options.idempotencyKey }),
            cancel: (id: number) => this.data<{ id: number; status: EnrollmentStatus }>('DELETE', `/enrollments/${id}`),
        };
        this.progress = {
            get: (params: { user_id: number; course_id: number }) =>
                this.data<Progress>('GET', '/progress', { query: params }),
        };
        this.certificates = {
            list: (params: PageParams & { user_id?: number; course_id?: number } = {}) =>
                this.paginate<Certificate>('/certificates', params),
            verify: (number: string) =>
                this.data<Certificate>('GET', `/certificates/${encodeURIComponent(number)}/verify`),
        };
        this.portal = {
            get: () => this.data<Portal>('GET', '/portal'),
        };
        this.members = {
            list: (params: PageParams & { role?: OrganizationRole } = {}) => this.paginate<Member>('/members', params),
            updateRole: (id: number, input: MemberRoleInput) =>
                this.data<Member>('PATCH', `/members/${id}`, { body: input }),
            remove: (id: number) => this.request<void>('DELETE', `/members/${id}`),
        };
        this.invitations = {
            list: (params: PageParams = {}) => this.paginate<Invitation>('/invitations', params),
            create: (input: InvitationInput, options: { idempotencyKey?: string } = {}) =>
                this.data<Invitation>('POST', '/invitations', { body: input, idempotencyKey: options.idempotencyKey }),
        };
        this.assessments = {
            list: (params: PageParams & { course_id?: number } = {}) =>
                this.paginate<Assessment>('/assessments', params),
            get: (id: number) => this.data<AssessmentDetail>('GET', `/assessments/${id}`),
            submissions: (id: number, params: PageParams & { user_id?: number } = {}) =>
                this.paginate<Submission>(`/assessments/${id}/submissions`, params),
        };
        this.analytics = {
            organization: () => this.data<OrganizationAnalytics>('GET', '/analytics/organization'),
            course: (id: number) => this.data<CourseAnalytics>('GET', `/analytics/courses/${id}`),
        };
        this.cohorts = {
            list: (params: { course_id?: number } = {}) => this.data<Cohort[]>('GET', '/cohorts', { query: params }),
        };
        this.liveSessions = {
            list: (params: { course_id?: number; upcoming?: boolean } = {}) =>
                this.data<LiveSession[]>('GET', '/live-sessions', { query: params }),
        };
        this.categories = {
            list: () => this.data<Category[]>('GET', '/categories'),
        };
        this.badges = {
            forUser: (userId: number) => this.data<BadgeAward[]>('GET', `/users/${userId}/badges`),
        };
        this.competencyFrameworks = {
            list: () => this.data<CompetencyFramework[]>('GET', '/competency-frameworks'),
        };
        this.learningPlans = {
            list: (params: { user_id?: number; status?: LearningPlan['status'] } = {}) =>
                this.data<LearningPlan[]>('GET', '/learning-plans', { query: params }),
        };
        this.webhookEndpoints = {
            list: () => this.data<WebhookEndpoint[]>('GET', '/webhook-endpoints'),
            create: (input: WebhookEndpointInput, options: { idempotencyKey?: string } = {}) =>
                this.data<WebhookEndpointWithSecret>('POST', '/webhook-endpoints', {
                    body: input,
                    idempotencyKey: options.idempotencyKey,
                }),
            get: (id: number) => this.data<WebhookEndpoint>('GET', `/webhook-endpoints/${id}`),
            update: (id: number, input: WebhookEndpointInput) =>
                this.data<WebhookEndpoint>('PUT', `/webhook-endpoints/${id}`, { body: input }),
            delete: (id: number) => this.request<void>('DELETE', `/webhook-endpoints/${id}`),
        };
    }

    /** Iterates every item across pages: `for await (const course of client.courses.list())`. */
    async *paginate<T>(path: string, params: PageParams & object = {}): AsyncGenerator<T, void, undefined> {
        let cursor = params.cursor;
        do {
            const page = await this.request<Page<T>>('GET', path, { query: { ...params, cursor } });
            yield* page.data;
            cursor = page.page_info.has_more ? (page.page_info.next_cursor ?? undefined) : undefined;
        } while (cursor);
    }

    async request<T>(
        method: 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE',
        path: string,
        options: { query?: Query; body?: unknown; idempotencyKey?: string } = {},
    ): Promise<T> {
        const url = new URL(this.baseUrl + path);
        for (const [key, value] of Object.entries(options.query ?? {}) as [string, unknown][]) {
            if (typeof value === 'string' || typeof value === 'number' || typeof value === 'boolean') {
                if (value !== '') url.searchParams.set(key, String(value));
            }
        }

        const headers: Record<string, string> = {
            accept: 'application/json',
            authorization: `Bearer ${this.apiKey}`,
            'user-agent': 'athenemy-sdk-typescript/0.1.0',
        };
        if (options.body !== undefined) headers['content-type'] = 'application/json';
        if (options.idempotencyKey) headers['idempotency-key'] = options.idempotencyKey;

        const retryable =
            method === 'GET' || method === 'DELETE' || method === 'PUT' || method === 'PATCH' || Boolean(options.idempotencyKey);
        for (let attempt = 0; ; attempt++) {
            const response = await this.fetchImpl(url, {
                method,
                headers,
                body: options.body === undefined ? undefined : JSON.stringify(options.body),
            });

            if (response.ok) {
                if (response.status === 204) return undefined as T;
                return (await response.json()) as T;
            }

            const shouldRetry =
                retryable && attempt < this.maxRetries && (response.status === 429 || response.status >= 500);
            if (shouldRetry) {
                const retryAfter = Number(response.headers.get('retry-after'));
                await sleep(Number.isFinite(retryAfter) && retryAfter > 0 ? retryAfter * 1000 : 250 * 2 ** attempt);
                continue;
            }

            throw await toError(response);
        }
    }

    private async data<T>(
        method: 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE',
        path: string,
        options: { query?: Query; body?: unknown; idempotencyKey?: string } = {},
    ) {
        return (await this.request<{ data: T }>(method, path, options)).data;
    }
}

async function toError(response: Response): Promise<AthenemyError> {
    const requestId = response.headers.get('x-request-id');
    try {
        const body = (await response.json()) as {
            error?: { code?: string; message?: string; request_id?: string; fields?: Record<string, string[]> };
        };
        const error = body.error ?? {};
        return new AthenemyError(
            response.status,
            error.code ?? 'request_error',
            error.message ?? response.statusText,
            error.request_id ?? requestId,
            error.fields,
        );
    } catch {
        return new AthenemyError(response.status, 'request_error', response.statusText, requestId);
    }
}

function sleep(ms: number) {
    return new Promise((resolve) => setTimeout(resolve, ms));
}
