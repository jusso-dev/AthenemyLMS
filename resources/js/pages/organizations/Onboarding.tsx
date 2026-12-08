import { Form } from '@inertiajs/react';

import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input } from '@/components/ui/form';
import { PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

export default function Onboarding() {
    return (
        <AppLayout title="Create an organisation">
            <PageHeader
                eyebrow="Get started"
                title="Create your organisation"
                description="Organisations hold your team, courses, branded portal and audit trail. You'll be its owner."
            />
            <Card className="max-w-xl">
                <CardHeader>
                    <CardTitle>Organisation details</CardTitle>
                    <CardDescription>You can change these later in organisation settings.</CardDescription>
                </CardHeader>
                <CardContent>
                    <Form action="/onboarding/organization" method="post" className="grid gap-4">
                        {({ errors, processing }) => (
                            <>
                                <Field label="Organisation name" htmlFor="name" error={errors.name}>
                                    <Input id="name" name="name" required autoFocus maxLength={120} />
                                </Field>
                                <Field
                                    label="Support email"
                                    htmlFor="support_email"
                                    error={errors.support_email}
                                    hint="Shown to learners on your portal. Optional."
                                >
                                    <Input id="support_email" name="support_email" type="email" />
                                </Field>
                                <Button type="submit" disabled={processing}>
                                    {processing ? 'Creating…' : 'Create organisation'}
                                </Button>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>
        </AppLayout>
    );
}
