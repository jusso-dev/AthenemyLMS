import { Form, Link } from '@inertiajs/react';
import { useState } from 'react';

import { Button } from '@/components/ui/button';
import { Field, Input } from '@/components/ui/form';
import { useT } from '@/i18n';
import AuthLayout from '@/layouts/auth-layout';

export default function TwoFactorChallenge() {
    const [recovery, setRecovery] = useState(false);
    const t = useT();

    return (
        <AuthLayout
            title={t('auth.two_factor.title')}
            description={recovery ? t('auth.two_factor.recovery_description') : t('auth.two_factor.code_description')}
        >
            <Form action="/two-factor-challenge" method="post" className="grid gap-4" resetOnError>
                {({ errors, processing }) => (
                    <>
                        <Field
                            label={recovery ? t('auth.two_factor.recovery_code') : t('auth.two_factor.code')}
                            htmlFor="code"
                            error={errors.code}
                        >
                            <Input
                                key={recovery ? 'recovery' : 'totp'}
                                id="code"
                                name="code"
                                inputMode={recovery ? 'text' : 'numeric'}
                                autoComplete="one-time-code"
                                required
                                autoFocus
                            />
                        </Field>
                        <Button type="submit" disabled={processing} className="w-full">
                            {processing ? t('auth.two_factor.verifying') : t('auth.two_factor.verify')}
                        </Button>
                        <div className="flex justify-between text-sm">
                            <button
                                type="button"
                                className="text-primary hover:underline"
                                onClick={() => setRecovery((value) => !value)}
                            >
                                {recovery ? t('auth.two_factor.use_code') : t('auth.two_factor.use_recovery')}
                            </button>
                            <Link href="/login" className="text-muted-foreground hover:underline">
                                {t('auth.back_to_login')}
                            </Link>
                        </div>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
