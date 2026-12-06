export type AssessmentType = 'quiz' | 'assignment' | 'survey';
export type QuestionType = 'multiple_choice' | 'multiple_select' | 'true_false' | 'short_answer' | 'long_answer';
export type FeedbackMode = 'immediate' | 'after_passing' | 'after_close' | 'hidden';
export type GradingMethod = 'highest' | 'latest' | 'first' | 'average';
export type SubmissionStatus = 'submitted' | 'graded' | 'returned';

export type Answer = number | number[] | string;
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
}

export interface AuthoredQuestion {
    id: number;
    type: QuestionType;
    prompt: string;
    options: string[];
    correct_answers: Array<number | string>;
    explanation: string | null;
    points: number;
}

export interface LearnerQuestion {
    id: number;
    type: QuestionType;
    prompt: string;
    options: string[];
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
