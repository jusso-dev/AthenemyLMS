import { Checkbox, Field, Input } from '@/components/ui/form';

export interface CohortOption {
    id: number;
    name: string;
}

export interface AssignmentDefaults {
    required?: boolean;
    auto_enroll_members?: boolean;
    auto_enroll_future_members?: boolean;
    target_roles?: string[];
    target_cohort_ids?: number[];
    due_days?: number | null;
}

const roles = [
    { value: 'owner', label: 'Owners' },
    { value: 'admin', label: 'Admins' },
    { value: 'instructor', label: 'Instructors' },
    { value: 'member', label: 'Members' },
];

/** Required-course assignment: who it targets, auto-enrolment, and a relative due date. */
export function AssignmentFields({
    prefix,
    defaults = {},
    cohorts = [],
    errors = {},
}: {
    prefix: string;
    defaults?: AssignmentDefaults;
    cohorts?: CohortOption[];
    errors?: Record<string, string | undefined>;
}) {
    return (
        <div className="grid gap-3">
            <div className="grid gap-2">
                <Checkbox
                    name="required"
                    value="1"
                    defaultChecked={defaults.required}
                    label="Required for targeted members"
                />
                <Checkbox
                    name="auto_enroll_members"
                    value="1"
                    defaultChecked={defaults.auto_enroll_members}
                    label="Enrol current members now"
                />
                <Checkbox
                    name="auto_enroll_future_members"
                    value="1"
                    defaultChecked={defaults.auto_enroll_future_members}
                    label="Auto-enrol members who join later"
                />
            </div>
            <fieldset className="grid gap-1">
                <legend className="mb-1 text-sm font-medium">Target roles (none = everyone)</legend>
                <div className="flex flex-wrap gap-x-4 gap-y-1">
                    {roles.map((role) => (
                        <Checkbox
                            key={role.value}
                            name="target_roles[]"
                            value={role.value}
                            defaultChecked={defaults.target_roles?.includes(role.value)}
                            label={role.label}
                        />
                    ))}
                </div>
            </fieldset>
            {cohorts.length > 0 ? (
                <fieldset className="grid gap-1">
                    <legend className="mb-1 text-sm font-medium">Or members of these cohorts</legend>
                    {cohorts.map((cohort) => (
                        <Checkbox
                            key={cohort.id}
                            name="target_cohort_ids[]"
                            value={cohort.id}
                            defaultChecked={defaults.target_cohort_ids?.includes(cohort.id)}
                            label={cohort.name}
                        />
                    ))}
                </fieldset>
            ) : null}
            <Field
                label="Due (days after enrolment)"
                htmlFor={`${prefix}-due-days`}
                error={errors.due_days}
                hint="Optional. Each learner gets their own deadline."
            >
                <Input
                    id={`${prefix}-due-days`}
                    name="due_days"
                    type="number"
                    min={1}
                    max={365}
                    defaultValue={defaults.due_days ?? ''}
                />
            </Field>
        </div>
    );
}
