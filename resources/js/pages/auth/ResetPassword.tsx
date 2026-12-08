import { Form } from '@inertiajs/react';

import { Button } from '@/components/ui/button';
import { Field, Input } from '@/components/ui/form';
import { useT } from '@/i18n';
import AuthLayout from '@/layouts/auth-layout';

export default function ResetPassword({ token, email }: { token: string; email: string }) {
    const t = useT();

    return (
        <AuthLayout title={t('auth.reset.title')}>
            <Form
                action="/reset-password"
                method="post"
                className="grid gap-4"
                resetOnError={['password', 'password_confirmation']}
            >
                {({ errors, processing }) => (
                    <>
                        <input type="hidden" name="token" value={token} />
                        <Field label={t('auth.email')} htmlFor="email" error={errors.email}>
                            <Input
                                id="email"
                                name="email"
                                type="email"
                                defaultValue={email}
                                readOnly
                                autoComplete="username"
                            />
                        </Field>
                        <Field label={t('auth.new_password')} htmlFor="password" error={errors.password}>
                            <Input
                                id="password"
                                name="password"
                                type="password"
                                autoComplete="new-password"
                                required
                                autoFocus
                            />
                        </Field>
                        <Field
                            label={t('auth.confirm_password')}
                            htmlFor="password_confirmation"
                            error={errors.password_confirmation}
                        >
                            <Input
                                id="password_confirmation"
                                name="password_confirmation"
                                type="password"
                                autoComplete="new-password"
                                required
                            />
                        </Field>
                        <Button type="submit" disabled={processing} className="w-full">
                            {t('auth.reset.submit')}
                        </Button>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
