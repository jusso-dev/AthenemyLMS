import { Form, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, Select, Textarea } from '@/components/ui/form';
import { Badge } from '@/components/ui/badge';
import { PageHeader } from '@/components/ui/misc';
import { useT } from '@/i18n';
import AppLayout from '@/layouts/app-layout';
import type { SharedProps } from '@/types';

interface Props {
    profile: {
        name: string;
        email: string;
        bio: string | null;
        website_url: string | null;
        timezone: string;
        image_url: string | null;
    };
    two_factor: TwoFactorState;
}

interface TwoFactorState {
    enabled: boolean;
    confirmed_at: string | null;
    recovery_codes_left: number;
    pending: { secret: string; qr_svg: string } | null;
    required: boolean;
}

function timezones(current: string) {
    const supported =
        (Intl as unknown as { supportedValuesOf?: (key: string) => string[] }).supportedValuesOf?.('timeZone') ?? [];
    return Array.from(new Set(['UTC', current, ...supported]));
}

export default function Settings({ profile, two_factor }: Props) {
    const [confirmation, setConfirmation] = useState('');
    const t = useT();

    return (
        <AppLayout title={t('settings.title')}>
            <PageHeader
                eyebrow={t('settings.eyebrow')}
                title={t('settings.title')}
                description={t('settings.description')}
            />
            <div className="grid max-w-3xl gap-6">
                <LanguageCard />
                <TwoFactorCard state={two_factor} />
                <Card>
                    <CardHeader>
                        <CardTitle>{t('settings.profile.title')}</CardTitle>
                        <CardDescription>
                            {t('settings.profile.signed_in_as', { email: profile.email })}
                        </CardDescription>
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
                                                alt={t('settings.profile.avatar_alt')}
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
                                            label={t('settings.profile.avatar')}
                                            htmlFor="avatar"
                                            error={errors.avatar}
                                            className="flex-1"
                                            hint={t('settings.profile.avatar_hint')}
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
                                    <Field label={t('settings.profile.name')} htmlFor="name" error={errors.name}>
                                        <Input
                                            id="name"
                                            name="name"
                                            defaultValue={profile.name}
                                            required
                                            autoComplete="name"
                                        />
                                    </Field>
                                    <Field label={t('settings.profile.bio')} htmlFor="bio" error={errors.bio}>
                                        <Textarea id="bio" name="bio" defaultValue={profile.bio ?? ''} />
                                    </Field>
                                    <Field
                                        label={t('settings.profile.website')}
                                        htmlFor="website_url"
                                        error={errors.website_url}
                                    >
                                        <Input
                                            id="website_url"
                                            name="website_url"
                                            type="url"
                                            defaultValue={profile.website_url ?? ''}
                                            placeholder="https://"
                                        />
                                    </Field>
                                    <Field
                                        label={t('settings.profile.timezone')}
                                        htmlFor="timezone"
                                        error={errors.timezone}
                                    >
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
                                            {t('settings.profile.save')}
                                        </Button>
                                    </div>
                                </>
                            )}
                        </Form>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>{t('settings.password.title')}</CardTitle>
                        <CardDescription>{t('settings.password.description')}</CardDescription>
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
                                        label={t('settings.password.current')}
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
                                    <Field label={t('auth.new_password')} htmlFor="password" error={errors.password}>
                                        <Input
                                            id="password"
                                            name="password"
                                            type="password"
                                            autoComplete="new-password"
                                            required
                                        />
                                    </Field>
                                    <Field label={t('settings.password.confirm')} htmlFor="password_confirmation">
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
                                            {t('settings.password.save')}
                                        </Button>
                                    </div>
                                </>
                            )}
                        </Form>
                    </CardContent>
                </Card>

                <Card className="border-destructive/40">
                    <CardHeader>
                        <CardTitle className="text-destructive">{t('settings.delete.title')}</CardTitle>
                        <CardDescription>{t('settings.delete.description')}</CardDescription>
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
                                    <Field label={t('auth.password')} htmlFor="delete-password" error={errors.password}>
                                        <Input
                                            id="delete-password"
                                            name="password"
                                            type="password"
                                            autoComplete="current-password"
                                            required
                                        />
                                    </Field>
                                    <Field
                                        label={t('settings.delete.confirm')}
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
                                            {t('settings.delete.submit')}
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

function TwoFactorCard({ state }: { state: TwoFactorState }) {
    const flash = usePage().flash as Record<string, unknown> | undefined;
    const recoveryCodes = Array.isArray(flash?.recovery_codes) ? (flash.recovery_codes as string[]) : null;

    return (
        <Card id="two-factor">
            <CardHeader>
                <CardTitle className="flex items-center gap-2">
                    Two-factor authentication
                    <Badge variant={state.enabled ? 'success' : 'outline'}>{state.enabled ? 'On' : 'Off'}</Badge>
                </CardTitle>
                <CardDescription>
                    Ask for a code from an authenticator app (such as 1Password, Google Authenticator or Authy) each
                    time you log in.
                </CardDescription>
            </CardHeader>
            <CardContent className="grid gap-4">
                {state.required && !state.enabled ? (
                    <p
                        role="alert"
                        className="rounded-md border border-warning/25 bg-warning-soft p-3 text-sm text-foreground"
                    >
                        An organisation you administer requires two-factor authentication. Set it up to reach its admin
                        pages.
                    </p>
                ) : null}

                {recoveryCodes ? (
                    <div className="rounded-md border bg-muted/40 p-4">
                        <p className="mb-2 text-sm font-medium">
                            Save these recovery codes somewhere safe. Each works once, and they won't be shown again.
                        </p>
                        <ul aria-label="Recovery codes" className="grid grid-cols-2 gap-1 font-mono text-sm">
                            {recoveryCodes.map((code) => (
                                <li key={code}>{code}</li>
                            ))}
                        </ul>
                    </div>
                ) : null}

                {state.enabled ? (
                    <>
                        <p className="text-sm text-muted-foreground">
                            {state.recovery_codes_left} recovery code{state.recovery_codes_left === 1 ? '' : 's'} left.
                        </p>
                        <Form
                            action="/dashboard/settings/two-factor"
                            method="delete"
                            errorBag="disable_two_factor"
                            resetOnError
                            className="grid gap-3 sm:grid-cols-[1fr_auto] sm:items-end"
                        >
                            {({ errors, processing }) => (
                                <>
                                    <Field
                                        label="Confirm password to turn off"
                                        htmlFor="disable-two-factor-password"
                                        error={errors.password}
                                    >
                                        <Input
                                            id="disable-two-factor-password"
                                            name="password"
                                            type="password"
                                            autoComplete="current-password"
                                            required
                                        />
                                    </Field>
                                    <Button type="submit" variant="outline" disabled={processing}>
                                        Turn off
                                    </Button>
                                </>
                            )}
                        </Form>
                    </>
                ) : state.pending ? (
                    <div className="grid gap-4 sm:grid-cols-[auto_1fr]">
                        <div
                            role="img"
                            aria-label="QR code for your authenticator app"
                            className="h-48 w-48 rounded-md border bg-white p-2 [&_svg]:h-full [&_svg]:w-full"
                            dangerouslySetInnerHTML={{ __html: state.pending.qr_svg }}
                        />
                        <div className="grid content-start gap-3">
                            <p className="text-sm">
                                Scan the QR code, or enter this setup key manually:
                                <code
                                    aria-label="Setup key"
                                    className="mt-1 block rounded bg-muted px-2 py-1 font-mono text-sm break-all"
                                >
                                    {state.pending.secret}
                                </code>
                            </p>
                            <Form
                                action="/dashboard/settings/two-factor"
                                method="put"
                                errorBag="two_factor"
                                resetOnError
                                options={{ preserveScroll: true }}
                                className="grid gap-3"
                            >
                                {({ errors, processing }) => (
                                    <>
                                        <Field
                                            label="Authentication code"
                                            htmlFor="two-factor-code"
                                            error={errors.code}
                                        >
                                            <Input
                                                id="two-factor-code"
                                                name="code"
                                                inputMode="numeric"
                                                autoComplete="one-time-code"
                                                required
                                                className="w-40"
                                            />
                                        </Field>
                                        <div>
                                            <Button type="submit" disabled={processing}>
                                                Confirm and turn on
                                            </Button>
                                        </div>
                                    </>
                                )}
                            </Form>
                        </div>
                    </div>
                ) : (
                    <div>
                        <Button
                            onClick={() => router.post('/dashboard/settings/two-factor', {}, { preserveScroll: true })}
                        >
                            Set up two-factor authentication
                        </Button>
                    </div>
                )}
            </CardContent>
        </Card>
    );
}

function LanguageCard() {
    const { auth, locales } = usePage<SharedProps>().props;
    const t = useT();

    return (
        <Card id="language">
            <CardHeader>
                <CardTitle>{t('settings.language.title')}</CardTitle>
                <CardDescription>{t('settings.language.description')}</CardDescription>
            </CardHeader>
            <CardContent>
                <Form
                    action="/dashboard/settings/locale"
                    method="put"
                    options={{ preserveScroll: true }}
                    className="grid gap-3 sm:grid-cols-[1fr_auto] sm:items-end"
                >
                    {({ errors, processing }) => (
                        <>
                            <Field label={t('settings.language.label')} htmlFor="locale" error={errors.locale}>
                                <Select id="locale" name="locale" defaultValue={auth.user?.locale ?? ''}>
                                    <option value="">{t('settings.language.organisation_default')}</option>
                                    {locales.map((locale) => (
                                        <option key={locale.code} value={locale.code} lang={locale.code}>
                                            {locale.label}
                                            {locale.machine_translated ? ` — ${t('settings.language.machine')}` : ''}
                                        </option>
                                    ))}
                                </Select>
                            </Field>
                            <Button type="submit" disabled={processing}>
                                {t('settings.language.save')}
                            </Button>
                        </>
                    )}
                </Form>
            </CardContent>
        </Card>
    );
}
