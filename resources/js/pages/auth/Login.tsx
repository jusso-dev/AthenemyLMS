import { Form, Link } from '@inertiajs/react';

import { Button } from '@/components/ui/button';
import { Checkbox, Field, Input } from '@/components/ui/form';
import AuthLayout from '@/layouts/auth-layout';

export default function Login() {
    return (
        <AuthLayout title="Log in" description="Welcome back. Continue where you left off.">
            <Form action="/login" method="post" className="grid gap-4" resetOnError={['password']}>
                {({ errors, processing }) => (
                    <>
                        <Field label="Email" htmlFor="email" error={errors.email}>
                            <Input id="email" name="email" type="email" autoComplete="username" required autoFocus />
                        </Field>
                        <Field label="Password" htmlFor="password" error={errors.password}>
                            <Input
                                id="password"
                                name="password"
                                type="password"
                                autoComplete="current-password"
                                required
                            />
                        </Field>
                        <div className="flex items-center justify-between">
                            <Checkbox name="remember" value="1" label="Remember me" />
                            <Link href="/forgot-password" className="text-sm text-primary hover:underline">
                                Forgot password?
                            </Link>
                        </div>
                        <Button type="submit" disabled={processing} className="w-full">
                            {processing ? 'Logging in…' : 'Log in'}
                        </Button>
                        <p className="text-center text-sm text-muted-foreground">
                            New here?{' '}
                            <Link href="/register" className="text-primary hover:underline">
                                Create an account
                            </Link>
                        </p>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
