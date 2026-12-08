export type AssessmentType = 'quiz' | 'assignment' | 'survey';
export type QuestionType =
    | 'multiple_choice'
    | 'multiple_select'
    | 'true_false'
    | 'short_answer'
    | 'long_answer'
    | 'matching'
    | 'ordering'
    | 'numerical'
    | 'cloze'
    | 'drag_drop_text';
export type WorkflowState =
    | 'not_marked'
    | 'in_marking'
    | 'ready_for_review'
    | 'in_review'
    | 'ready_for_release'
    | 'released';
export type ModerationMethod = 'average' | 'highest' | 'moderator';
export type ReopenMethod = 'attempt_limit' | 'never' | 'manual' | 'until_pass';
export type Aggregation = 'inherit' | 'mean' | 'natural' | 'simple_weighted_mean' | 'weighted_mean';
export type FeedbackMode = 'immediate' | 'after_passing' | 'after_close' | 'hidden';
export type GradingMethod = 'highest' | 'latest' | 'first' | 'average';
export type SubmissionStatus = 'submitted' | 'graded' | 'returned';

export type Answer = number | number[] | string | Array<number | string | null>;
export type Answers = Record<string, Answer>;

export interface CourseRef {
    id: number;
    title: string;
    slug: string;
}

export interface Assessment {
    id: number;
    course_id: number;
    section_id: number | null;
    question_bank_id: number | null;
    grade_category_id: number | null;
    title: string;
    description: string | null;
    type: AssessmentType;
    passing_score: number;
    required_for_completion: boolean;
    max_attempts: number | null;
    time_limit_minutes: number | null;
    feedback_mode: FeedbackMode;
    grading_method: GradingMethod;
    shuffle_questions: boolean;
    random_question_count: number | null;
    opens_at: string | null;
    closes_at: string | null;
    position: number;
    marking_workflow: boolean;
    moderation_method: ModerationMethod;
    blind_marking: boolean;
    identities_revealed_at: string | null;
    team_submission: boolean;
    due_at: string | null;
    grading_due_at: string | null;
    late_penalty_per_day: number;
    late_penalty_max: number;
    submission_statement: string | null;
    word_limit: number | null;
    accepted_file_types: string[];
    max_files: number;
    drafts_enabled: boolean;
    reopen_method: ReopenMethod;
    scale_id: number | null;
    grade_weight: number;
    grades_hidden_until: string | null;
    questions_per_page: number;
    review_options: ReviewOptions | null;
}

export type ReviewTiming = 'during' | 'immediately' | 'open' | 'closed';
export type ReviewItem = 'correctness' | 'marks' | 'feedback' | 'answer';
export type ReviewOptions = Record<ReviewTiming, Record<ReviewItem, boolean>>;

export interface SubmissionFile {
    id: number;
    name: string;
    size: number;
    is_pdf: boolean;
    media: 'audio' | 'video' | null;
    annotations: Record<string, AnnotationItem[]>;
    annotated: boolean;
}

export type AnnotationItem =
    | { id: string; type: 'comment'; x: number; y: number; text: string }
    | { id: string; type: 'highlight'; x: number; y: number; w: number; h: number }
    | { id: string; type: 'stamp'; x: number; y: number; stamp: 'tick' | 'cross' | 'question' | 'star' }
    | { id: string; type: 'draw'; points: [number, number][] };

export interface AuthoredQuestion {
    id: number;
    type: QuestionType;
    prompt: string;
    options: QuestionOptions;
    correct_answers: Array<number | string | Record<string, unknown>>;
    explanation: string | null;
    points: number;
}

/** Options are a plain list for choice questions and an object for the richer types. */
export type QuestionOptions =
    | string[]
    | {
          stems?: string[];
          choices?: string[];
          items?: string[];
          units?: { unit: string; multiplier: number }[];
          parts?: { type: 'short_answer' | 'multi_choice' | 'numerical'; weight: number; choices: string[] | null }[];
          min_words?: number;
          max_words?: number;
      };

export function optionList(options: QuestionOptions): string[] {
    return Array.isArray(options) ? options : [];
}

export function optionObject(options: QuestionOptions) {
    return Array.isArray(options) ? {} : options;
}

export interface LearnerQuestion {
    id: number;
    type: QuestionType;
    prompt: string;
    options: QuestionOptions;
    points: number;
}

export interface RubricCriterion {
    id: number;
    title: string;
    description: string | null;
    points: number;
    position: number;
}

export interface BankRef {
    id: number;
    title: string;
    shared: boolean;
}

export const assessmentTypeLabels: Record<AssessmentType, string> = {
    quiz: 'Quiz',
    assignment: 'Assignment',
    survey: 'Survey',
};

export const questionTypeLabels: Record<QuestionType, string> = {
    multiple_choice: 'Multiple choice',
    multiple_select: 'Multiple select',
    true_false: 'True / false',
    short_answer: 'Short answer',
    long_answer: 'Essay (manual grading)',
    matching: 'Matching',
    ordering: 'Ordering',
    numerical: 'Numerical (with tolerance)',
    cloze: 'Embedded answers (cloze)',
    drag_drop_text: 'Drag words into text',
};

export const workflowLabels: Record<WorkflowState, string> = {
    not_marked: 'Not marked',
    in_marking: 'In marking',
    ready_for_review: 'Marking completed',
    in_review: 'In review',
    ready_for_release: 'Ready for release',
    released: 'Released',
};

export const moderationLabels: Record<ModerationMethod, string> = {
    moderator: 'A moderator decides the final mark',
    average: 'Average of the markers',
    highest: 'Highest marker',
};

export const reopenLabels: Record<ReopenMethod, string> = {
    attempt_limit: 'Any time, up to the attempt limit',
    never: 'Never',
    manual: 'Only when a marker reopens it',
    until_pass: 'Automatically until the learner passes',
};

export const aggregationLabels: Record<Aggregation, string> = {
    inherit: 'Follow the gradebook setting',
    mean: 'Mean of grades',
    natural: 'Natural (sum of points)',
    simple_weighted_mean: 'Simple weighted mean (graded items only)',
    weighted_mean: 'Weighted mean (item weights)',
};

export const feedbackModeLabels: Record<FeedbackMode, string> = {
    immediate: 'Immediately after submitting',
    after_passing: 'Only once the learner passes',
    after_close: 'After the closing time',
    hidden: 'Never shown to learners',
};

export const gradingMethodLabels: Record<GradingMethod, string> = {
    highest: 'Highest attempt',
    latest: 'Latest attempt',
    first: 'First attempt',
    average: 'Average of attempts',
};

export const statusLabels: Record<SubmissionStatus, string> = {
    submitted: 'Awaiting grading',
    graded: 'Graded',
    returned: 'Returned',
};

export function manageUrl(course: CourseRef, path = '') {
    return `/dashboard/courses/${course.slug}${path}`;
}

export function learnUrl(course: CourseRef, assessmentId: number, path = '') {
    return `/learn/${course.slug}/assessments/${assessmentId}${path}`;
}
