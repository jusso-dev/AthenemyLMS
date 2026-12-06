import { Form, router } from '@inertiajs/react';
import { ArrowLeft, Trash2, Users } from 'lucide-react';
import { useState } from 'react';

import { manageUrl, type AssessmentType, type CourseRef } from '@/components/assessments/types';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, InputError, Select } from '@/components/ui/form';
import { PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface Override {
    id: number;
    user_id: number | null;
    team_id: number | null;
    due_at: string | null;
    closes_at: string | null;
    time_limit_minutes: number | null;
    max_attempts: number | null;
}

interface Props {
    course: CourseRef;
    assessment: {
        id: number;
        title: string;
        type: AssessmentType;
        due_at: string | null;
        closes_at: string | null;
        time_limit_minutes: number | null;
        max_attempts: number | null;
        team_submission: boolean;
    };
    overrides: Override[];
    learners: { id: number; name: string; email: string }[];
    teams: { id: number; name: string; member_ids: number[] }[];
}

function toIso(value: FormDataEntryValue | null) {
    return typeof value === 'string' && value ? new Date(value).toISOString() : null;
}

export default function Overrides({ course, assessment, overrides, learners, teams }: Props) {
    const base = manageUrl(course, `/assessments/${assessment.id}`);
    const [target, setTarget] = useState<'user' | 'team'>('user');
    const learnerName = (id: number | null) => learners.find((learner) => learner.id === id)?.name ?? '—';
    const teamName = (id: number | null) => teams.find((team) => team.id === id)?.name ?? '—';
    const [members, setMembers] = useState<number[]>([]);

    return (
        <AppLayout title={`Overrides · ${assessment.title}`}>
            <LinkButton variant="ghost" href={base} className="mb-4">
                <ArrowLeft className="h-4 w-4" /> {assessment.title}
            </LinkButton>
            <PageHeader
                eyebrow={course.title}
                title="Overrides and extensions"
                description="Give individual learners or teams a different due date, cut-off, time limit or number of attempts. A learner's own override wins over their team's."
            />

            <div className="grid gap-6">
                <Card>
                    <CardHeader>
                        <CardTitle>Add an override</CardTitle>
                        <p className="text-sm text-muted-foreground">
                            Defaults: due {assessment.due_at ? formatDateTime(assessment.due_at) : 'not set'}, cut-off{' '}
                            {assessment.closes_at ? formatDateTime(assessment.closes_at) : 'not set'}, time limit{' '}
                            {assessment.time_limit_minutes ?? 'none'}, attempts {assessment.max_attempts ?? 'unlimited'}
                            .
                        </p>
                    </CardHeader>
                    <CardContent>
                        <Form
                            action={`${base}/overrides`}
                            method="post"
                            transform={(data) => ({
                                user_id: target === 'user' ? Number(data.user_id) || null : null,
                                team_id: target === 'team' ? Number(data.team_id) || null : null,
                                due_at: toIso(data.due_at as string),
                                closes_at: toIso(data.closes_at as string),
                                time_limit_minutes: data.time_limit_minutes ? Number(data.time_limit_minutes) : null,
                                max_attempts: data.max_attempts ? Number(data.max_attempts) : null,
                            })}
                            options={{ preserveScroll: true }}
                            resetOnSuccess
                            className="grid gap-4"
                            aria-label="New override"
                        >
                            {({ errors, processing }) => (
                                <>
                                    <div className="grid gap-4 sm:grid-cols-2">
                                        <Field label="Applies to" htmlFor="override-target">
                                            <Select
                                                id="override-target"
                                                value={target}
                                                onChange={(e) => setTarget(e.target.value as 'user' | 'team')}
                                            >
                                                <option value="user">A learner</option>
                                                <option value="team" disabled={!teams.length}>
                                                    A team
                                                </option>
                                            </Select>
                                        </Field>
                                        {target === 'user' ? (
                                            <Field label="Learner" htmlFor="override-user" error={errors.user_id}>
                                                <Select id="override-user" name="user_id" required>
                                                    <option value="">Choose…</option>
                                                    {learners.map((learner) => (
                                                        <option key={learner.id} value={learner.id}>
                                                            {learner.name} ({learner.email})
                                                        </option>
                                                    ))}
                                                </Select>
                                            </Field>
                                        ) : (
                                            <Field label="Team" htmlFor="override-team" error={errors.team_id}>
                                                <Select id="override-team" name="team_id" required>
                                                    <option value="">Choose…</option>
                                                    {teams.map((team) => (
                                                        <option key={team.id} value={team.id}>
                                                            {team.name}
                                                        </option>
                                                    ))}
                                                </Select>
                                            </Field>
                                        )}
                                        <Field label="Due" htmlFor="override-due" error={errors.due_at}>
                                            <Input id="override-due" name="due_at" type="datetime-local" />
                                        </Field>
                                        <Field label="Cut-off" htmlFor="override-closes" error={errors.closes_at}>
                                            <Input id="override-closes" name="closes_at" type="datetime-local" />
                                        </Field>
                                        <Field
                                            label="Time limit (minutes)"
                                            htmlFor="override-time"
                                            error={errors.time_limit_minutes}
                                        >
                                            <Input id="override-time" name="time_limit_minutes" type="number" min={1} />
                                        </Field>
                                        <Field
                                            label="Attempts allowed"
                                            htmlFor="override-attempts"
                                            error={errors.max_attempts}
                                        >
                                            <Input id="override-attempts" name="max_attempts" type="number" min={1} />
                                        </Field>
                                    </div>
                                    <div>
                                        <Button type="submit" disabled={processing}>
                                            Save override
                                        </Button>
                                    </div>
                                </>
                            )}
                        </Form>
                    </CardContent>
                </Card>

                {overrides.length ? (
                    <Table>
                        <thead>
                            <tr>
                                <Th>For</Th>
                                <Th>Due</Th>
                                <Th>Cut-off</Th>
                                <Th>Time limit</Th>
                                <Th>Attempts</Th>
                                <Th />
                            </tr>
                        </thead>
                        <tbody>
                            {overrides.map((row) => (
                                <tr key={row.id}>
                                    <Td>{row.user_id ? learnerName(row.user_id) : `Team: ${teamName(row.team_id)}`}</Td>
                                    <Td>{row.due_at ? formatDateTime(row.due_at) : '—'}</Td>
                                    <Td>{row.closes_at ? formatDateTime(row.closes_at) : '—'}</Td>
                                    <Td>{row.time_limit_minutes ?? '—'}</Td>
                                    <Td>{row.max_attempts ?? '—'}</Td>
                                    <Td className="text-right">
                                        <Button
                                            variant="ghost"
                                            size="icon"
                                            aria-label="Remove override"
                                            onClick={() =>
                                                router.delete(`${base}/overrides/${row.id}`, { preserveScroll: true })
                                            }
                                        >
                                            <Trash2 className="h-4 w-4" />
                                        </Button>
                                    </Td>
                                </tr>
                            ))}
                        </tbody>
                    </Table>
                ) : null}

                <Card>
                    <CardHeader>
                        <CardTitle className="flex items-center gap-2">
                            <Users className="h-5 w-5" /> Teams
                        </CardTitle>
                        <p className="text-sm text-muted-foreground">
                            {assessment.team_submission
                                ? 'Each team hands in once; every member gets the team grade unless a marker overrides it.'
                                : 'Turn on group submission in the assessment settings to use teams.'}
                        </p>
                    </CardHeader>
                    <CardContent className="grid gap-4">
                        {teams.length ? (
                            <ul className="grid gap-2">
                                {teams.map((team) => (
                                    <li
                                        key={team.id}
                                        className="flex items-center justify-between gap-2 rounded-md border px-3 py-2 text-sm"
                                    >
                                        <span>
                                            <span className="font-medium">{team.name}</span>{' '}
                                            <span className="text-muted-foreground">
                                                {team.member_ids.map((id) => learnerName(id)).join(', ') ||
                                                    'No members'}
                                            </span>
                                        </span>
                                        <Button
                                            variant="ghost"
                                            size="icon"
                                            aria-label={`Remove ${team.name}`}
                                            onClick={() =>
                                                router.delete(`${base}/teams/${team.id}`, { preserveScroll: true })
                                            }
                                        >
                                            <Trash2 className="h-4 w-4" />
                                        </Button>
                                    </li>
                                ))}
                            </ul>
                        ) : null}
                        <Form
                            action={`${base}/teams`}
                            method="post"
                            transform={(data) => ({ name: data.name, user_ids: members })}
                            options={{ preserveScroll: true }}
                            onSuccess={() => setMembers([])}
                            resetOnSuccess
                            className="grid gap-3"
                            aria-label="New team"
                        >
                            {({ errors, processing }) => (
                                <>
                                    <Field label="Team name" htmlFor="team-name" error={errors.name}>
                                        <Input id="team-name" name="name" />
                                    </Field>
                                    <fieldset className="grid gap-1">
                                        <legend className="mb-1 text-sm font-medium">Members</legend>
                                        <div className="grid max-h-48 gap-1 overflow-auto sm:grid-cols-2">
                                            {learners.map((learner) => (
                                                <label key={learner.id} className="flex items-center gap-2 text-sm">
                                                    <input
                                                        type="checkbox"
                                                        className="h-4 w-4 accent-[var(--primary)]"
                                                        checked={members.includes(learner.id)}
                                                        onChange={(e) =>
                                                            setMembers(
                                                                e.target.checked
                                                                    ? [...members, learner.id]
                                                                    : members.filter((id) => id !== learner.id),
                                                            )
                                                        }
                                                    />
                                                    {learner.name}
                                                </label>
                                            ))}
                                        </div>
                                        <InputError message={errors.user_ids} />
                                    </fieldset>
                                    <div className="flex flex-wrap gap-2">
                                        <Button type="submit" disabled={processing}>
                                            Create team
                                        </Button>
                                        <Button
                                            variant="outline"
                                            onClick={() =>
                                                router.post(
                                                    `${base}/teams`,
                                                    { from_cohorts: true },
                                                    { preserveScroll: true },
                                                )
                                            }
                                        >
                                            One team per cohort
                                        </Button>
                                        <Button
                                            variant="outline"
                                            onClick={() =>
                                                router.post(
                                                    `${base}/teams`,
                                                    { from_groups: true },
                                                    { preserveScroll: true },
                                                )
                                            }
                                        >
                                            One team per course group
                                        </Button>
                                    </div>
                                </>
                            )}
                        </Form>
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
