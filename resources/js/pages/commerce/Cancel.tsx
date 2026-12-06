import { CircleSlash } from 'lucide-react';

import { LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import AppLayout from '@/layouts/app-layout';

export default function Cancel({ retry_url }: { retry_url: string | null }) {
    return (
        <AppLayout title="Checkout cancelled">
            <Card className="mx-auto max-w-xl">
                <CardHeader className="items-center text-center">
                    <CircleSlash className="h-10 w-10 text-muted-foreground" aria-hidden="true" />
                    <CardTitle className="font-serif text-xl font-semibold">Checkout cancelled</CardTitle>
                    <CardDescription>
                        No payment was taken. You can return to checkout whenever you're ready.
                    </CardDescription>
                </CardHeader>
                <CardContent className="flex flex-wrap justify-center gap-2">
                    {retry_url ? <LinkButton href={retry_url}>Return to checkout</LinkButton> : null}
                    <LinkButton href="/courses" variant="outline">
                        Browse courses
                    </LinkButton>
                </CardContent>
            </Card>
        </AppLayout>
    );
}
