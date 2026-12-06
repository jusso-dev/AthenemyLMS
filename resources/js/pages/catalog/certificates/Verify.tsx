import { Form } from '@inertiajs/react';
import { ShieldCheck } from 'lucide-react';

import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Field, Input } from '@/components/ui/form';
import PublicLayout from '@/layouts/public-layout';

export default function VerifyCertificate() {
    return (
        <PublicLayout title="Verify a certificate — Athenemy">
            <section className="mx-auto max-w-xl px-4 py-16 sm:px-6">
                <ShieldCheck className="h-10 w-10 text-gold" aria-hidden="true" />
                <h1 className="mt-3 font-serif text-3xl font-semibold tracking-tight">Verify a certificate</h1>
                <p className="mt-2 text-muted-foreground">
                    Enter the certificate number printed on an Athenemy certificate to confirm it is genuine and still
                    valid.
                </p>
                <Card className="mt-8">
                    <CardContent className="pt-6">
                        <Form action="/certificates/verify" method="get" className="flex flex-col gap-4">
                            <Field label="Certificate number" htmlFor="number" hint="For example ATH-2026-ABCDEFGHJK">
                                <Input
                                    id="number"
                                    name="number"
                                    required
                                    maxLength={64}
                                    autoComplete="off"
                                    spellCheck={false}
                                    className="font-mono uppercase"
                                />
                            </Field>
                            <Button type="submit">Verify</Button>
                        </Form>
                    </CardContent>
                </Card>
            </section>
        </PublicLayout>
    );
}
