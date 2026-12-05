import { Form, Link } from '@inertiajs/react';

import { Button } from '@/components/ui/button';
import { Field, Input } from '@/components/ui/form';
import AuthLayout from '@/layouts/auth-layout';

export default function ForgotPassword() {
    return (
        <AuthLayout title="Reset your password" description="We'll email you a link to choose a new password.">
            <Form action="/forgot-password" method="post" className="grid gap-4">
                {({ errors, processing }) => (
                    <>
                        <Field label="Email" htmlFor="email" error={errors.email}>
                            <Input id="email" name="email" type="email" autoComplete="username" required autoFocus />
                        </Field>
                        <Button type="submit" disabled={processing} className="w-full">
                            Email reset link
                        </Button>
                        <Link href="/login" className="text-center text-sm text-primary hover:underline">
                            Back to log in
                        </Link>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
