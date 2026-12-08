import { Form, Link } from '@inertiajs/react';

import { Button } from '@/components/ui/button';
import { Field, Input } from '@/components/ui/form';
import { useT } from '@/i18n';
import AuthLayout from '@/layouts/auth-layout';

export default function ForgotPassword() {
    const t = useT();

    return (
        <AuthLayout title={t('auth.forgot.title')} description={t('auth.forgot.description')}>
            <Form action="/forgot-password" method="post" className="grid gap-4">
                {({ errors, processing }) => (
                    <>
                        <Field label={t('auth.email')} htmlFor="email" error={errors.email}>
                            <Input id="email" name="email" type="email" autoComplete="username" required autoFocus />
                        </Field>
                        <Button type="submit" disabled={processing} className="w-full">
                            {t('auth.forgot.submit')}
                        </Button>
                        <Link href="/login" className="text-center text-sm text-primary hover:underline">
                            {t('auth.back_to_login')}
                        </Link>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
