import { Form, Link } from '@inertiajs/react';
import { useState } from 'react';

import { Button } from '@/components/ui/button';
import { Field, Input } from '@/components/ui/form';
import AuthLayout from '@/layouts/auth-layout';

export default function TwoFactorChallenge() {
    const [recovery, setRecovery] = useState(false);

    return (
        <AuthLayout
            title="Two-factor authentication"
            description={
                recovery ? 'Enter one of your recovery codes.' : 'Enter the 6-digit code from your authenticator app.'
            }
        >
            <Form action="/two-factor-challenge" method="post" className="grid gap-4" resetOnError>
                {({ errors, processing }) => (
                    <>
                        <Field
                            label={recovery ? 'Recovery code' : 'Authentication code'}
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
                            {processing ? 'Verifying…' : 'Verify'}
                        </Button>
                        <div className="flex justify-between text-sm">
                            <button
                                type="button"
                                className="text-primary hover:underline"
                                onClick={() => setRecovery((value) => !value)}
                            >
                                {recovery ? 'Use an authentication code' : 'Use a recovery code'}
                            </button>
                            <Link href="/login" className="text-muted-foreground hover:underline">
                                Back to log in
                            </Link>
                        </div>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
