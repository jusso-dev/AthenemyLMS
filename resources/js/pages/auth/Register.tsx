import { Form, Link } from '@inertiajs/react';

import { Button } from '@/components/ui/button';
import { Field, Input } from '@/components/ui/form';
import { useT } from '@/i18n';
import AuthLayout from '@/layouts/auth-layout';

export default function Register() {
    const t = useT();

    return (
        <AuthLayout title={t('auth.register.title')} description={t('auth.register.description')}>
            <Form
                action="/register"
                method="post"
                className="grid gap-4"
                resetOnError={['password', 'password_confirmation']}
            >
                {({ errors, processing }) => (
                    <>
                        <Field label={t('auth.full_name')} htmlFor="name" error={errors.name}>
                            <Input id="name" name="name" autoComplete="name" required autoFocus />
                        </Field>
                        <Field label={t('auth.email')} htmlFor="email" error={errors.email}>
                            <Input id="email" name="email" type="email" autoComplete="username" required />
                        </Field>
                        <Field
                            label={t('auth.password')}
                            htmlFor="password"
                            error={errors.password}
                            hint={t('auth.password_hint')}
                        >
                            <Input id="password" name="password" type="password" autoComplete="new-password" required />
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
                        <Button type="submit" disabled={processing} className="w-full" variant="gold">
                            {processing ? t('auth.register.submitting') : t('auth.register.submit')}
                        </Button>
                        <p className="text-center text-sm text-muted-foreground">
                            {t('auth.register.have_account')}{' '}
                            <Link href="/login" className="text-primary hover:underline">
                                {t('auth.login.submit')}
                            </Link>
                        </p>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
