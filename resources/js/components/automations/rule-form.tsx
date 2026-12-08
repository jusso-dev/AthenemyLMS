import { Form } from '@inertiajs/react';
import { useState } from 'react';

import { Button } from '@/components/ui/button';
import { Checkbox, Field, Input, Select, Textarea } from '@/components/ui/form';

export interface Option {
    id: number;
    name?: string;
    title?: string;
    url?: string;
}

export interface RuleOptions {
    event_types: string[];
    actions: { value: string; label: string }[];
    templates: { value: string; label: string; subject: string }[];
    courses: Option[];
    cohorts: Option[];
    endpoints: Option[];
}

export interface RuleRow {
    id: number;
    name: string;
    event_type: string;
    action_type: string;
    enabled: boolean;
    config: Record<string, unknown> & { conditions?: { course_id?: number } };
    runs: number;
    failed_runs: number;
}

const eventLabels: Record<string, string> = {
    'user.registered': 'User registers',
    'user.invited': 'User invited to organisation',
    'member.joined': 'Member joins organisation',
    'member.removed': 'Member removed from organisation',
    'enrollment.created': 'Learner enrols',
    'enrollment.cancelled': 'Enrolment cancelled',
    'required_course.assigned': 'Required course assigned',
    'lesson.completed': 'Lesson completed',
    'course.completed': 'Course completed',
    'certificate.issued': 'Certificate issued',
    'assessment.submitted': 'Assessment submitted',
    'assessment.graded': 'Assessment graded',
    'payment.succeeded': 'Payment succeeded',
    'payment.failed': 'Payment failed',
    'payment.refunded': 'Payment refunded',
    'discussion.replied': 'Discussion reply received',
    'live_session.scheduled': 'Live session scheduled',
    'learner.inactive': 'Learner inactive (daily scan)',
    'enrollment.due_soon': 'Enrolment due soon (daily scan)',
    'course.overdue': 'Course overdue (daily scan)',
    'subscription.payment_failed': 'Subscription payment failed',
};

export function eventLabel(event: string) {
    return eventLabels[event] ?? event;
}

function text(value: unknown) {
    return typeof value === 'string' || typeof value === 'number' ? String(value) : '';
}

/** Recipe builder: when <trigger> [for <course>], do <action> with its settings. */
export function RuleForm({
    action,
    method,
    rule,
    options,
    submitLabel,
}: {
    action: string;
    method: 'post' | 'put';
    rule?: RuleRow;
    options: RuleOptions;
    submitLabel: string;
}) {
    const [eventType, setEventType] = useState(rule?.event_type ?? 'enrollment.created');
    const [actionType, setActionType] = useState(rule?.action_type ?? 'send_email');
    const config = rule?.config ?? {};
    const prefix = rule ? `rule-${rule.id}` : 'new-rule';

    return (
        <Form action={action} method={method} className="grid gap-4" resetOnSuccess={!rule}>
            {({ errors, processing }) => (
                <>
                    <Field label="Name" htmlFor={`${prefix}-name`} error={errors.name}>
                        <Input
                            id={`${prefix}-name`}
                            name="name"
                            defaultValue={rule?.name}
                            placeholder="Welcome new learners"
                            required
                            maxLength={120}
                        />
                    </Field>
                    <div className="grid gap-4 sm:grid-cols-2">
                        <Field label="When" htmlFor={`${prefix}-event`} error={errors.event_type}>
                            <Select
                                id={`${prefix}-event`}
                                name="event_type"
                                value={eventType}
                                onChange={(event) => setEventType(event.target.value)}
                            >
                                {options.event_types.map((event) => (
                                    <option key={event} value={event}>
                                        {eventLabel(event)}
                                    </option>
                                ))}
                            </Select>
                        </Field>
                        <Field
                            label="Only for course"
                            htmlFor={`${prefix}-condition`}
                            error={errors.condition_course_id}
                            hint="Optional condition"
                        >
                            <Select
                                id={`${prefix}-condition`}
                                name="condition_course_id"
                                defaultValue={text(config.conditions?.course_id)}
                            >
                                <option value="">Any course</option>
                                {options.courses.map((course) => (
                                    <option key={course.id} value={course.id}>
                                        {course.title}
                                    </option>
                                ))}
                            </Select>
                        </Field>
                    </div>
                    {eventType === 'learner.inactive' ? (
                        <Field label="Inactive for (days)" htmlFor={`${prefix}-inactive`} error={errors.inactive_days}>
                            <Input
                                id={`${prefix}-inactive`}
                                name="inactive_days"
                                type="number"
                                min={1}
                                max={365}
                                defaultValue={text(config.inactive_days) || '7'}
                            />
                        </Field>
                    ) : null}
                    {eventType === 'enrollment.due_soon' ? (
                        <Field
                            label="Remind when due within (days)"
                            htmlFor={`${prefix}-within`}
                            error={errors.within_days}
                        >
                            <Input
                                id={`${prefix}-within`}
                                name="within_days"
                                type="number"
                                min={1}
                                max={90}
                                defaultValue={text(config.within_days) || '3'}
                            />
                        </Field>
                    ) : null}
                    <Field label="Then" htmlFor={`${prefix}-action`} error={errors.action_type}>
                        <Select
                            id={`${prefix}-action`}
                            name="action_type"
                            value={actionType}
                            onChange={(event) => setActionType(event.target.value)}
                        >
                            {options.actions.map((item) => (
                                <option key={item.value} value={item.value}>
                                    {item.label}
                                </option>
                            ))}
                        </Select>
                    </Field>

                    {actionType === 'send_email' || actionType === 'notify_admins' ? (
                        <>
                            <Field label="Email template" htmlFor={`${prefix}-template`} error={errors.template}>
                                <Select
                                    id={`${prefix}-template`}
                                    name="template"
                                    defaultValue={text(config.template) || 'welcome'}
                                >
                                    {options.templates.map((template) => (
                                        <option key={template.value} value={template.value}>
                                            {template.label}
                                        </option>
                                    ))}
                                </Select>
                            </Field>
                            <Field
                                label="Subject"
                                htmlFor={`${prefix}-subject`}
                                error={errors.subject}
                                hint="Optional. {course} and {due} are filled in."
                            >
                                <Input
                                    id={`${prefix}-subject`}
                                    name="subject"
                                    defaultValue={text(config.subject)}
                                    maxLength={200}
                                />
                            </Field>
                            <Field
                                label="Intro line"
                                htmlFor={`${prefix}-intro`}
                                error={errors.intro}
                                hint="Optional text shown above the template body."
                            >
                                <Textarea
                                    id={`${prefix}-intro`}
                                    name="intro"
                                    defaultValue={text(config.intro)}
                                    maxLength={1000}
                                />
                            </Field>
                        </>
                    ) : null}
                    {actionType === 'in_app' ? (
                        <Field
                            label="Notification title"
                            htmlFor={`${prefix}-title`}
                            error={errors.title}
                            hint="Optional. {course} is filled in."
                        >
                            <Input
                                id={`${prefix}-title`}
                                name="title"
                                defaultValue={text(config.title)}
                                maxLength={200}
                            />
                        </Field>
                    ) : null}
                    {actionType === 'enroll_in_course' ? (
                        <Field label="Enrol in" htmlFor={`${prefix}-course`} error={errors.course_id}>
                            <Select
                                id={`${prefix}-course`}
                                name="course_id"
                                defaultValue={text(config.course_id)}
                                required
                            >
                                <option value="">Choose a course</option>
                                {options.courses.map((course) => (
                                    <option key={course.id} value={course.id}>
                                        {course.title}
                                    </option>
                                ))}
                            </Select>
                        </Field>
                    ) : null}
                    {actionType === 'add_to_cohort' ? (
                        <Field label="Cohort" htmlFor={`${prefix}-cohort`} error={errors.cohort_id}>
                            <Select
                                id={`${prefix}-cohort`}
                                name="cohort_id"
                                defaultValue={text(config.cohort_id)}
                                required
                            >
                                <option value="">Choose a cohort</option>
                                {options.cohorts.map((cohort) => (
                                    <option key={cohort.id} value={cohort.id}>
                                        {cohort.name}
                                    </option>
                                ))}
                            </Select>
                        </Field>
                    ) : null}
                    {actionType === 'webhook' ? (
                        <Field
                            label="Webhook endpoint"
                            htmlFor={`${prefix}-endpoint`}
                            error={errors.webhook_endpoint_id}
                        >
                            <Select
                                id={`${prefix}-endpoint`}
                                name="webhook_endpoint_id"
                                defaultValue={text(config.webhook_endpoint_id)}
                                required
                            >
                                <option value="">Choose an endpoint</option>
                                {options.endpoints.map((endpoint) => (
                                    <option key={endpoint.id} value={endpoint.id}>
                                        {endpoint.url}
                                    </option>
                                ))}
                            </Select>
                        </Field>
                    ) : null}

                    <Checkbox name="enabled" value="1" defaultChecked={rule?.enabled ?? true} label="Enabled" />
                    <Button type="submit" disabled={processing}>
                        {submitLabel}
                    </Button>
                </>
            )}
        </Form>
    );
}
