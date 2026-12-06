import { Form } from '@inertiajs/react';

import { OrganizationShell } from '@/components/organizations/organization-shell';
import type { OrgRole, Organization } from '@/components/organizations/types';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input } from '@/components/ui/form';

interface Privacy {
    allow_public_catalog: boolean;
    allow_public_certificates: boolean;
    require_mfa_for_admins: boolean;
    data_retention_days: number | null;
    export_training_records_enabled: boolean;
}

interface Props {
    organization: Organization;
    privacy: Privacy;
    viewer_role: OrgRole | null;
}

export default function PrivacyPage({ organization, privacy, viewer_role }: Props) {
    return (
        <OrganizationShell
            organization={organization}
            viewerRole={viewer_role}
            title="Privacy & compliance"
            description="Control what the public can see and how long learner data is kept. Every change is recorded in the audit log."
        >
            <Card className="max-w-2xl">
                <CardHeader>
                    <CardTitle>Settings</CardTitle>
                </CardHeader>
                <CardContent>
                    <Form
                        action={`/dashboard/organizations/${organization.id}/privacy`}
                        method="put"
                        className="grid gap-4"
                    >
                        {({ errors, processing }) => (
                            <>
                                <Checkbox
                                    name="allow_public_catalog"
                                    value="1"
                                    defaultChecked={privacy.allow_public_catalog}
                                    label="Show the course catalogue on the public portal and embeds"
                                />
                                <Checkbox
                                    name="allow_public_certificates"
                                    value="1"
                                    defaultChecked={privacy.allow_public_certificates}
                                    label="Allow anyone with a certificate number to verify it"
                                />
                                <Checkbox
                                    name="require_mfa_for_admins"
                                    value="1"
                                    defaultChecked={privacy.require_mfa_for_admins}
                                    label="Require multi-factor authentication for owners and admins"
                                />
                                <Checkbox
                                    name="export_training_records_enabled"
                                    value="1"
                                    defaultChecked={privacy.export_training_records_enabled}
                                    label="Allow training record exports"
                                />
                                <Field
                                    label="Data retention (days)"
                                    htmlFor="data_retention_days"
                                    error={errors.data_retention_days}
                                    hint="Leave blank to keep records indefinitely. Minimum 30 days."
                                >
                                    <Input
                                        id="data_retention_days"
                                        name="data_retention_days"
                                        type="number"
                                        min={30}
                                        max={3650}
                                        defaultValue={privacy.data_retention_days ?? ''}
                                        className="w-40"
                                    />
                                </Field>
                                <div>
                                    <Button type="submit" disabled={processing}>
                                        Save privacy settings
                                    </Button>
                                </div>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>
        </OrganizationShell>
    );
}
