import { Form, Link, router } from '@inertiajs/react';
import { AlertTriangle, BookOpen, CheckCircle2, Lock, TicketPercent } from 'lucide-react';
import { useState } from 'react';

import { Badge } from '@/components/ui/badge';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input } from '@/components/ui/form';
import { PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatMoney } from '@/lib/utils';

interface Quote {
    price_cents: number;
    discount_cents: number;
    amount_cents: number;
    currency: string;
    coupon_code: string | null;
}

interface Offer {
    course_id: number;
    title: string;
    slug: string;
    headline: string;
    price_cents: number;
    list_price_cents: number;
    currency: string;
}

interface Props {
    bump: Offer | null;
    product: { title: string; slug: string; subtitle: string | null; thumbnail_url: string | null };
    kind: 'course' | 'bundle';
    action: string;
    courses: string[];
    quote: Quote;
    coupon_error: string | null;
    already_enrolled: boolean;
    payments_available: boolean;
    simulated: boolean;
}

export default function Checkout({
    bump,
    product,
    kind,
    action,
    courses,
    quote,
    coupon_error,
    already_enrolled,
    payments_available,
    simulated,
}: Props) {
    const [coupon, setCoupon] = useState(quote.coupon_code ?? '');
    const [addBump, setAddBump] = useState(false);
    const bumpCents = bump && addBump ? bump.price_cents : 0;
    const total = quote.amount_cents + bumpCents;
    const free = total === 0;
    const blocked = !free && !payments_available;

    function applyCoupon() {
        router.get(action, coupon ? { coupon } : {}, { preserveScroll: true, preserveState: true });
    }

    return (
        <AppLayout title={`Checkout · ${product.title}`}>
            <PageHeader
                eyebrow={kind === 'bundle' ? 'Bundle checkout' : 'Course checkout'}
                title={product.title}
                description={product.subtitle ?? undefined}
            />

            <div className="grid gap-6 lg:grid-cols-[1fr_22rem]">
                <Card>
                    <CardHeader>
                        <CardTitle>
                            {kind === 'bundle' ? `${courses.length} courses included` : 'What you get'}
                        </CardTitle>
                        <CardDescription>
                            Lifetime access to the course content, progress tracking and certificates where enabled.
                        </CardDescription>
                    </CardHeader>
                    <CardContent>
                        <ul className="grid gap-2">
                            {courses.map((title) => (
                                <li key={title} className="flex items-center gap-2 text-sm">
                                    <BookOpen className="h-4 w-4 text-gold" aria-hidden="true" />
                                    {title}
                                </li>
                            ))}
                        </ul>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>Order summary</CardTitle>
                    </CardHeader>
                    <CardContent className="grid gap-4">
                        {already_enrolled ? (
                            <div
                                role="status"
                                className="flex items-start gap-2 rounded-md border border-success/25 bg-success-soft p-3 text-sm text-foreground"
                            >
                                <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0" aria-hidden="true" />
                                You already have access to{' '}
                                {kind === 'bundle' ? 'every course in this bundle' : 'this course'}.
                            </div>
                        ) : null}

                        <dl className="grid gap-2 text-sm">
                            <div className="flex justify-between">
                                <dt className="text-muted-foreground">Price</dt>
                                <dd className="tabular-nums">{formatMoney(quote.price_cents, quote.currency)}</dd>
                            </div>
                            {quote.discount_cents > 0 ? (
                                <div className="flex justify-between">
                                    <dt className="text-muted-foreground">
                                        Coupon <Badge variant="gold">{quote.coupon_code}</Badge>
                                    </dt>
                                    <dd className="tabular-nums">
                                        −{formatMoney(quote.discount_cents, quote.currency)}
                                    </dd>
                                </div>
                            ) : null}
                            {bumpCents > 0 && bump ? (
                                <div className="flex justify-between">
                                    <dt className="text-muted-foreground">{bump.title}</dt>
                                    <dd className="tabular-nums">{formatMoney(bumpCents, bump.currency)}</dd>
                                </div>
                            ) : null}
                            <div className="flex justify-between border-t pt-2 text-base font-semibold">
                                <dt>Total</dt>
                                <dd className="tabular-nums" data-testid="checkout-total">
                                    {formatMoney(total, quote.currency)}
                                </dd>
                            </div>
                        </dl>

                        <div className="grid gap-2">
                            <Field label="Coupon code" htmlFor="coupon" error={coupon_error ?? undefined}>
                                <div className="flex gap-2">
                                    <Input
                                        id="coupon"
                                        value={coupon}
                                        onChange={(event) => setCoupon(event.target.value.toUpperCase())}
                                        placeholder="WELCOME20"
                                        autoComplete="off"
                                        aria-invalid={coupon_error ? true : undefined}
                                    />
                                    <Button variant="outline" onClick={applyCoupon}>
                                        <TicketPercent className="h-4 w-4" aria-hidden="true" />
                                        Apply
                                    </Button>
                                </div>
                            </Field>
                        </div>

                        {bump && !already_enrolled ? (
                            <div className="rounded-md border border-dashed border-gold bg-accent/40 p-3 text-sm">
                                <label className="flex cursor-pointer items-start gap-2">
                                    <input
                                        type="checkbox"
                                        className="mt-1 h-4 w-4"
                                        checked={addBump}
                                        onChange={(event) => setAddBump(event.target.checked)}
                                        aria-describedby="bump-detail"
                                    />
                                    <span>
                                        <strong>{bump.headline}</strong>
                                        <span id="bump-detail" className="block text-muted-foreground">
                                            Add {bump.title} for {formatMoney(bump.price_cents, bump.currency)}
                                            {bump.price_cents < bump.list_price_cents
                                                ? ` (usually ${formatMoney(bump.list_price_cents, bump.currency)})`
                                                : ''}
                                        </span>
                                    </span>
                                </label>
                            </div>
                        ) : null}

                        {blocked ? (
                            <div
                                role="alert"
                                className="flex items-start gap-2 rounded-md border border-warning/25 bg-warning-soft p-3 text-sm text-foreground"
                            >
                                <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0" aria-hidden="true" />
                                <span>
                                    <strong>Payments are not configured.</strong> An administrator needs to add Stripe
                                    keys before this can be purchased.
                                </span>
                            </div>
                        ) : null}

                        {already_enrolled ? (
                            <LinkButton href={kind === 'bundle' ? '/dashboard/my-courses' : `/learn/${product.slug}`}>
                                Go to {kind === 'bundle' ? 'my courses' : 'course'}
                            </LinkButton>
                        ) : (
                            <Form
                                action={action}
                                method="post"
                                transform={(data) => ({ ...data, coupon_code: coupon, add_bump: addBump })}
                            >
                                {({ processing, errors }) => (
                                    <div className="grid gap-2">
                                        {errors.coupon_code ? (
                                            <p role="alert" className="text-sm text-destructive">
                                                {errors.coupon_code}
                                            </p>
                                        ) : null}
                                        <Button
                                            type="submit"
                                            variant="gold"
                                            disabled={processing || blocked}
                                            className="w-full"
                                        >
                                            <Lock className="h-4 w-4" aria-hidden="true" />
                                            {processing
                                                ? 'Starting checkout…'
                                                : free
                                                  ? 'Enrol now'
                                                  : `Pay ${formatMoney(total, quote.currency)}`}
                                        </Button>
                                        <p className="text-center text-xs text-muted-foreground">
                                            {free
                                                ? 'No payment needed.'
                                                : simulated
                                                  ? 'Development mode: payment will be simulated.'
                                                  : 'Secure payment by Stripe.'}
                                        </p>
                                    </div>
                                )}
                            </Form>
                        )}

                        <Link
                            href={kind === 'course' ? `/courses/${product.slug}` : '/courses'}
                            className="text-center text-sm text-primary hover:underline"
                        >
                            Back to {kind === 'course' ? 'course' : 'catalogue'}
                        </Link>
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
