import { Link } from '@inertiajs/react';
import { MailX } from 'lucide-react';

import PublicLayout from '@/layouts/public-layout';

export default function Unsubscribed({ category }: { category: string }) {
    return (
        <PublicLayout title="Unsubscribed">
            <section className="mx-auto max-w-lg px-6 py-20 text-center">
                <MailX className="mx-auto h-10 w-10 text-gold" aria-hidden="true" />
                <h1 className="mt-4 text-2xl font-semibold">You're unsubscribed</h1>
                <p className="mt-2 text-muted-foreground">
                    You won't receive automated <strong>{category}</strong> emails any more. In-app notifications are
                    unchanged.
                </p>
                <p className="mt-6 text-sm">
                    <Link href="/dashboard/notifications/preferences" className="text-primary hover:underline">
                        Manage all notification preferences
                    </Link>
                </p>
            </section>
        </PublicLayout>
    );
}
