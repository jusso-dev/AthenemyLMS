import { Form, Link } from '@inertiajs/react';

import { Button } from '@/components/ui/button';
import { Checkbox, Field, Input } from '@/components/ui/form';
import { useT } from '@/i18n';
import AuthLayout from '@/layouts/auth-layout';

export default function Login() {
    const t = useT();

    return (
        <AuthLayout title={t('auth.login.title')} description={t('auth.login.description')}>
            <Form action="/login" method="post" className="grid gap-4" resetOnError={['password']}>
                {({ errors, processing }) => (
                    <>
                        <Field label={t('auth.email')} htmlFor="email" error={errors.email}>
                            <Input id="email" name="email" type="email" autoComplete="username" required autoFocus />
                        </Field>
                        <Field label={t('auth.password')} htmlFor="password" error={errors.password}>
                            <Input
                                id="password"
                                name="password"
                                type="password"
                                autoComplete="current-password"
                                required
                            />
                        </Field>
                        <div className="flex items-center justify-between">
                            <Checkbox name="remember" value="1" label={t('auth.login.remember')} />
                            <Link href="/forgot-password" className="text-sm text-primary hover:underline">
                                {t('auth.login.forgot')}
                            </Link>
                        </div>
                        <Button type="submit" disabled={processing} className="w-full">
                            {processing ? t('auth.login.submitting') : t('auth.login.submit')}
                        </Button>
                        <p className="text-center text-sm text-muted-foreground">
                            {t('auth.login.new_here')}{' '}
                            <Link href="/register" className="text-primary hover:underline">
                                {t('auth.login.create_account')}
                            </Link>
                        </p>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
