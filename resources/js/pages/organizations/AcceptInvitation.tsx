import { Form, Link, usePage } from '@inertiajs/react';

import { Button, LinkButton } from '@/components/ui/button';
import AuthLayout from '@/layouts/auth-layout';
import { formatDate } from '@/lib/utils';
import type { SharedProps } from '@/types';

interface Props {
    invitation: {
        token: string;
        email: string;
        role: string;
        organization: string;
        expires_at: string;
        open: boolean;
    };
    email_matches: boolean;
}

export default function AcceptInvitation({ invitation, email_matches }: Props) {
    const { auth } = usePage<SharedProps>().props;

    return (
        <AuthLayout
            title={`Join ${invitation.organization}`}
            description={`You've been invited to join as ${invitation.role}.`}
        >
            <div className="grid gap-4 text-sm">
                {!invitation.open ? (
                    <p
                        role="alert"
                        className="rounded-md border border-amber-300 bg-amber-50 p-3 text-amber-900 dark:bg-amber-950 dark:text-amber-100"
                    >
                        This invitation is no longer available. Ask an organisation admin to send a new one.
                    </p>
                ) : auth.user && email_matches ? (
                    <>
                        <p>
                            Signed in as <strong>{auth.user.email}</strong>. This invitation expires on{' '}
                            {formatDate(invitation.expires_at)}.
                        </p>
                        <Form action={`/invitations/${invitation.token}`} method="post">
                            {({ processing }) => (
                                <Button type="submit" disabled={processing} className="w-full">
                                    Accept and join {invitation.organization}
                                </Button>
                            )}
                        </Form>
                    </>
                ) : auth.user ? (
                    <>
                        <p role="alert">
                            This invitation was sent to <strong>{invitation.email}</strong>, but you're signed in as{' '}
                            <strong>{auth.user.email}</strong>. Log out and sign in with the invited address to accept
                            it.
                        </p>
                        <Link href="/logout" method="post" as="button" className="text-primary hover:underline">
                            Log out
                        </Link>
                    </>
                ) : (
                    <>
                        <p>
                            This invitation is for <strong>{invitation.email}</strong>. Create an account or log in with
                            that email address, then return to this link. New accounts with that email join
                            automatically.
                        </p>
                        <div className="grid gap-2 sm:grid-cols-2">
                            <LinkButton href="/register">Create account</LinkButton>
                            <LinkButton href="/login" variant="outline">
                                Log in
                            </LinkButton>
                        </div>
                    </>
                )}
            </div>
        </AuthLayout>
    );
}
