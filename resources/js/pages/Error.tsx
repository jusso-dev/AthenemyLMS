import { Head, Link } from '@inertiajs/react';

export default function Error({ error }: { error: { status: number; message: string } }) {
    return (
        <div className="flex min-h-screen flex-col items-center justify-center gap-4 px-6 text-center">
            <Head title={`${error.status}`} />
            <img src="/athenemy-mark.svg" alt="" className="h-12 w-12 rounded-md" />
            <p className="font-serif text-5xl font-semibold text-primary">{error.status}</p>
            <p className="max-w-md text-muted-foreground">{error.message}</p>
            <Link href="/" className="text-sm text-primary underline">
                Go home
            </Link>
        </div>
    );
}
