import { Form, router } from '@inertiajs/react';
import { ExternalLink, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { AwardStateBadge, BadgeMedal } from '@/components/badges/badge-medal';
import { BadgeForm } from '@/components/badges/badge-form';
import type { AwardState, BadgeClass, CriteriaOptions } from '@/components/badges/types';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, Select, Textarea } from '@/components/ui/form';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDate } from '@/lib/utils';

interface Recipient {
    uuid: string;
    user_id: number;
    name: string;
    email: string;
    method: 'auto' | 'manual';
    reason: string | null;
    awarded_by: string | null;
    issued_at: string;
    expires_at: string | null;
    revoked_at: string | null;
    revocation_reason: string | null;
}

interface Props {
    badge: BadgeClass;
    organization: { id: number; name: string } | null;
    recipients: Recipient[];
    options: CriteriaOptions;
    can_award: boolean;
    learners: { id: number; name: string; email: string }[];
    has_image: boolean;
}

function stateOf(recipient: Recipient): AwardState {
    if (recipient.revoked_at) return 'revoked';
    if (recipient.expires_at && new Date(recipient.expires_at) <= new Date()) return 'expired';
    return 'valid';
}

function RevokeForm({ recipient, onDone }: { recipient: Recipient; onDone: () => void }) {
    return (
        <Form
            action={`/dashboard/badge-awards/${recipient.uuid}/revocation`}
            method="post"
            options={{ preserveScroll: true }}
            onSuccess={onDone}
            className="mt-2 grid gap-2"
        >
            {({ errors, processing }) => (
                <>
                    <Field label="Reason for revoking" htmlFor={`revoke-${recipient.uuid}`} error={errors.reason}>
                        <Input id={`revoke-${recipient.uuid}`} name="reason" required maxLength={1000} />
                    </Field>
                    <div className="flex gap-2">
                        <Button type="submit" size="sm" variant="destructive" disabled={processing}>
                            Revoke badge
                        </Button>
                        <Button size="sm" variant="ghost" onClick={onDone}>
                            Cancel
                        </Button>
                    </div>
                </>
            )}
        </Form>
    );
}

export default function BadgeShow({ badge, organization, recipients, options, can_award, learners }: Props) {
    const [revoking, setRevoking] = useState<string | null>(null);
    const held = new Set(recipients.filter((recipient) => !recipient.revoked_at).map((recipient) => recipient.user_id));
    const available = learners.filter((learner) => !held.has(learner.id));

    return (
        <AppLayout title={`${badge.name} · Badge`}>
            <PageHeader
                eyebrow={organization?.name ?? 'Site badge'}
                title={badge.name}
                description={badge.description}
                actions={
                    <>
                        <LinkButton href={`/badges/${badge.uuid}`} variant="ghost" target="_blank" rel="noreferrer">
                            <ExternalLink className="h-4 w-4" aria-hidden="true" /> Badge class JSON
                        </LinkButton>
                        <Button
                            variant="outline"
                            onClick={() => {
                                if (confirm(`Delete "${badge.name}"? Badges already issued will be archived instead.`))
                                    router.delete(`/dashboard/badges/${badge.id}`);
                            }}
                        >
                            <Trash2 className="h-4 w-4" aria-hidden="true" /> Delete
                        </Button>
                    </>
                }
            />

            <div className="mb-6 grid gap-6 lg:grid-cols-[1fr_2fr]">
                <Card>
                    <CardContent className="flex flex-col items-center gap-3 pt-6 text-center">
                        <BadgeMedal src={`/badges/${badge.uuid}/image`} name={badge.name} className="h-32 w-32" />
                        <p className="text-sm text-muted-foreground">
                            {badge.expiry_days
                                ? `Expires ${badge.expiry_days} days after it is awarded`
                                : 'Never expires'}
                        </p>
                    </CardContent>
                </Card>

                {can_award ? (
                    <Card>
                        <CardHeader>
                            <CardTitle>Award by hand</CardTitle>
                            <CardDescription>The reason is kept with the award and in the audit log.</CardDescription>
                        </CardHeader>
                        <CardContent>
                            {badge.status !== 'active' ? (
                                <p className="text-sm text-muted-foreground">Activate the badge to award it.</p>
                            ) : (
                                <Form
                                    action={`/dashboard/badges/${badge.id}/awards`}
                                    method="post"
                                    options={{ preserveScroll: true }}
                                    resetOnSuccess
                                    className="grid gap-3"
                                >
                                    {({ errors, processing }) => (
                                        <>
                                            <Field label="Learner" htmlFor="award-user" error={errors.user_id}>
                                                <Select id="award-user" name="user_id" required defaultValue="">
                                                    <option value="" disabled>
                                                        Choose a learner…
                                                    </option>
                                                    {available.map((learner) => (
                                                        <option key={learner.id} value={learner.id}>
                                                            {learner.name} ({learner.email})
                                                        </option>
                                                    ))}
                                                </Select>
                                            </Field>
                                            <Field label="Reason" htmlFor="award-reason" error={errors.reason}>
                                                <Textarea
                                                    id="award-reason"
                                                    name="reason"
                                                    rows={2}
                                                    maxLength={1000}
                                                    required
                                                />
                                            </Field>
                                            <div>
                                                <Button type="submit" disabled={processing}>
                                                    Award badge
                                                </Button>
                                            </div>
                                        </>
                                    )}
                                </Form>
                            )}
                        </CardContent>
                    </Card>
                ) : null}
            </div>

            <Card className="mb-6">
                <CardHeader>
                    <CardTitle>Recipients</CardTitle>
                </CardHeader>
                <CardContent>
                    {recipients.length === 0 ? (
                        <EmptyState title="Nobody has earned this badge yet" />
                    ) : (
                        <Table>
                            <thead>
                                <tr>
                                    <Th>Learner</Th>
                                    <Th>How</Th>
                                    <Th>Issued</Th>
                                    <Th>State</Th>
                                    <Th className="text-right">
                                        <span className="sr-only">Actions</span>
                                    </Th>
                                </tr>
                            </thead>
                            <tbody>
                                {recipients.map((recipient) => (
                                    <tr key={recipient.uuid}>
                                        <Td>
                                            <div className="font-medium">{recipient.name}</div>
                                            <div className="text-xs text-muted-foreground">{recipient.email}</div>
                                        </Td>
                                        <Td>
                                            {recipient.method === 'auto'
                                                ? 'Automatically'
                                                : `By ${recipient.awarded_by ?? 'a teacher'}`}
                                            {recipient.reason ? (
                                                <div className="text-xs text-muted-foreground">{recipient.reason}</div>
                                            ) : null}
                                        </Td>
                                        <Td>
                                            {formatDate(recipient.issued_at)}
                                            {recipient.expires_at ? (
                                                <div className="text-xs text-muted-foreground">
                                                    Expires {formatDate(recipient.expires_at)}
                                                </div>
                                            ) : null}
                                        </Td>
                                        <Td>
                                            <AwardStateBadge state={stateOf(recipient)} />
                                            {recipient.revocation_reason ? (
                                                <div className="text-xs text-muted-foreground">
                                                    {recipient.revocation_reason}
                                                </div>
                                            ) : null}
                                        </Td>
                                        <Td className="text-right">
                                            <div className="flex justify-end gap-1">
                                                <LinkButton
                                                    href={`/badges/assertions/${recipient.uuid}`}
                                                    variant="ghost"
                                                    size="sm"
                                                >
                                                    Verify<span className="sr-only"> {recipient.name}'s badge</span>
                                                </LinkButton>
                                                {!recipient.revoked_at && revoking !== recipient.uuid ? (
                                                    <Button
                                                        variant="ghost"
                                                        size="sm"
                                                        onClick={() => setRevoking(recipient.uuid)}
                                                    >
                                                        Revoke<span className="sr-only"> {recipient.name}'s badge</span>
                                                    </Button>
                                                ) : null}
                                            </div>
                                            {revoking === recipient.uuid ? (
                                                <RevokeForm recipient={recipient} onDone={() => setRevoking(null)} />
                                            ) : null}
                                        </Td>
                                    </tr>
                                ))}
                            </tbody>
                        </Table>
                    )}
                </CardContent>
            </Card>

            <Card>
                <CardHeader>
                    <CardTitle>Edit badge</CardTitle>
                    <CardDescription>
                        Changing the criteria awards anyone who now qualifies; it never takes badges away.
                    </CardDescription>
                </CardHeader>
                <CardContent>
                    <BadgeForm
                        action={`/dashboard/badges/${badge.id}`}
                        method="put"
                        options={options}
                        badge={badge}
                        submitLabel="Save badge"
                    />
                </CardContent>
            </Card>
        </AppLayout>
    );
}
