import { Form } from '@inertiajs/react';
import { useState } from 'react';

import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, Textarea } from '@/components/ui/form';
import { PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

interface Props {
    profile: {
        name: string;
        email: string;
        bio: string | null;
        website_url: string | null;
        timezone: string;
        image_url: string | null;
    };
}

function timezones(current: string) {
    const supported =
        (Intl as unknown as { supportedValuesOf?: (key: string) => string[] }).supportedValuesOf?.('timeZone') ?? [];
    return Array.from(new Set(['UTC', current, ...supported]));
}

export default function Settings({ profile }: Props) {
    const [confirmation, setConfirmation] = useState('');

    return (
        <AppLayout title="Settings">
            <PageHeader eyebrow="Account" title="Settings" description="Manage your profile, password and account." />
            <div className="grid max-w-3xl gap-6">
                <Card>
                    <CardHeader>
                        <CardTitle>Profile</CardTitle>
                        <CardDescription>Signed in as {profile.email}.</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <Form
                            action="/dashboard/settings/profile"
                            method="post"
                            options={{ preserveScroll: true }}
                            className="grid gap-4"
                        >
                            {({ errors, processing }) => (
                                <>
                                    <div className="flex items-center gap-4">
                                        {profile.image_url ? (
                                            <img
                                                src={profile.image_url}
                                                alt="Your avatar"
                                                className="h-16 w-16 rounded-full object-cover"
                                            />
                                        ) : (
                                            <div
                                                className="flex h-16 w-16 items-center justify-center rounded-full bg-gold text-xl font-semibold text-navy"
                                                aria-hidden="true"
                                            >
                                                {profile.name.slice(0, 1).toUpperCase()}
                                            </div>
                                        )}
                                        <Field
                                            label="Avatar"
                                            htmlFor="avatar"
                                            error={errors.avatar}
                                            className="flex-1"
                                            hint="PNG, JPEG or WebP up to 2 MB."
                                        >
                                            <Input
                                                id="avatar"
                                                name="avatar"
                                                type="file"
                                                accept="image/*"
                                                className="py-1.5"
                                            />
                                        </Field>
                                    </div>
                                    <Field label="Name" htmlFor="name" error={errors.name}>
                                        <Input
                                            id="name"
                                            name="name"
                                            defaultValue={profile.name}
                                            required
                                            autoComplete="name"
                                        />
                                    </Field>
                                    <Field label="Bio" htmlFor="bio" error={errors.bio}>
                                        <Textarea id="bio" name="bio" defaultValue={profile.bio ?? ''} />
                                    </Field>
                                    <Field label="Website" htmlFor="website_url" error={errors.website_url}>
                                        <Input
                                            id="website_url"
                                            name="website_url"
                                            type="url"
                                            defaultValue={profile.website_url ?? ''}
                                            placeholder="https://"
                                        />
                                    </Field>
                                    <Field label="Timezone" htmlFor="timezone" error={errors.timezone}>
                                        <Input
                                            id="timezone"
                                            name="timezone"
                                            list="timezones"
                                            defaultValue={profile.timezone}
                                            required
                                        />
                                        <datalist id="timezones">
                                            {timezones(profile.timezone).map((zone) => (
                                                <option key={zone} value={zone} />
                                            ))}
                                        </datalist>
                                    </Field>
                                    <div>
                                        <Button type="submit" disabled={processing}>
                                            Save profile
                                        </Button>
                                    </div>
                                </>
                            )}
                        </Form>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>Change password</CardTitle>
                        <CardDescription>Changing your password signs you out on every other device.</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <Form
                            action="/dashboard/settings/password"
                            method="put"
                            errorBag="password"
                            resetOnSuccess
                            resetOnError
                            options={{ preserveScroll: true }}
                            className="grid gap-4"
                        >
                            {({ errors, processing }) => (
                                <>
                                    <Field
                                        label="Current password"
                                        htmlFor="current_password"
                                        error={errors.current_password}
                                    >
                                        <Input
                                            id="current_password"
                                            name="current_password"
                                            type="password"
                                            autoComplete="current-password"
                                            required
                                        />
                                    </Field>
                                    <Field label="New password" htmlFor="password" error={errors.password}>
                                        <Input
                                            id="password"
                                            name="password"
                                            type="password"
                                            autoComplete="new-password"
                                            required
                                        />
                                    </Field>
                                    <Field label="Confirm new password" htmlFor="password_confirmation">
                                        <Input
                                            id="password_confirmation"
                                            name="password_confirmation"
                                            type="password"
                                            autoComplete="new-password"
                                            required
                                        />
                                    </Field>
                                    <div>
                                        <Button type="submit" disabled={processing}>
                                            Update password
                                        </Button>
                                    </div>
                                </>
                            )}
                        </Form>
                    </CardContent>
                </Card>

                <Card className="border-destructive/40">
                    <CardHeader>
                        <CardTitle className="text-destructive">Delete account</CardTitle>
                        <CardDescription>
                            This permanently removes your account, enrolments and progress. Transfer ownership of any
                            organisation you solely own first.
                        </CardDescription>
                    </CardHeader>
                    <CardContent>
                        <Form
                            action="/dashboard/settings/account"
                            method="delete"
                            errorBag="delete_account"
                            resetOnError={['password']}
                            className="grid gap-4"
                        >
                            {({ errors, processing }) => (
                                <>
                                    <Field label="Password" htmlFor="delete-password" error={errors.password}>
                                        <Input
                                            id="delete-password"
                                            name="password"
                                            type="password"
                                            autoComplete="current-password"
                                            required
                                        />
                                    </Field>
                                    <Field
                                        label='Type "DELETE" to confirm'
                                        htmlFor="confirmation"
                                        error={errors.confirmation}
                                    >
                                        <Input
                                            id="confirmation"
                                            name="confirmation"
                                            value={confirmation}
                                            onChange={(event) => setConfirmation(event.target.value)}
                                            required
                                            autoComplete="off"
                                        />
                                    </Field>
                                    <div>
                                        <Button
                                            type="submit"
                                            variant="destructive"
                                            disabled={processing || confirmation !== 'DELETE'}
                                        >
                                            Delete my account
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
