import { Form, Link, router } from '@inertiajs/react';
import { AlertTriangle, BadgePercent, Boxes, Pencil, Plus, Trash2 } from 'lucide-react';
import { useState, type FormEvent } from 'react';

import { BundleEditor, type Bundle, type CourseOption } from '@/components/commerce/bundle-editor';
import { CouponEditor, type Coupon } from '@/components/commerce/coupon-editor';
import {
    AffiliatesPanel,
    EnrollmentEmailPanel,
    FunnelsPanel,
    PlansPanel,
    type AffiliateRow,
    type EmailSettings,
    type Funnel,
    type Plan,
} from '@/components/commerce/growth-panels';
import { PaymentStatusBadge, type PaymentStatus } from '@/components/commerce/payment-status-badge';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, Select } from '@/components/ui/form';
import { EmptyState, PageHeader, Stat, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDate, formatMoney } from '@/lib/utils';
import type { Paginated } from '@/types';

interface Organization {
    id: number;
    name: string;
    slug: string;
}

interface Revenue {
    currency: string;
    payments: number;
    gross_cents: number;
    refunded_cents: number;
    net_cents: number;
}

interface PaymentRow {
    id: number;
    customer: string;
    email: string;
    product: string;
    status: PaymentStatus;
    amount_cents: number;
    discount_cents: number;
    refunded_amount_cents: number;
    currency: string;
    dispute_status: string | null;
    created_at: string;
    refundable: boolean;
}

interface Props {
    organizations: Organization[];
    organization: Organization;
    revenue: Revenue[];
    payments: Paginated<PaymentRow>;
    filters: { status: PaymentStatus | null; search: string | null };
    coupons: Coupon[];
    bundles: Bundle[];
    courses: CourseOption[];
    payments_available: boolean;
    plans: Plan[];
    affiliates: AffiliateRow[];
    funnels: Funnel[];
    email_settings: EmailSettings;
    app_url: string;
}

const statuses: PaymentStatus[] = ['paid', 'partially_refunded', 'refunded', 'disputed', 'failed'];

export default function CommerceIndex({
    organizations,
    organization,
    revenue,
    payments,
    filters,
    coupons,
    bundles,
    courses,
    payments_available,
    plans,
    affiliates,
    funnels,
    email_settings,
    app_url,
}: Props) {
    const [editingCoupon, setEditingCoupon] = useState<number | 'new' | null>(null);
    const [editingBundle, setEditingBundle] = useState<number | 'new' | null>(null);
    const [refunding, setRefunding] = useState<number | null>(null);

    function filter(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        const data = new FormData(event.currentTarget);
        router.get(
            '/dashboard/commerce',
            {
                organization: organization.id,
                status: data.get('status') || undefined,
                search: data.get('search') || undefined,
            },
            { preserveScroll: true, preserveState: true },
        );
    }

    function destroy(url: string, label: string) {
        if (window.confirm(`Delete ${label}? This cannot be undone.`)) router.delete(url, { preserveScroll: true });
    }

    return (
        <AppLayout title="Commerce">
            <PageHeader
                title="Commerce"
                description="Revenue, payments, coupons, bundles, subscriptions, affiliates and checkout offers."
                actions={
                    organizations.length > 1 ? (
                        <Select
                            aria-label="Organisation"
                            value={organization.id}
                            onChange={(e) => router.get('/dashboard/commerce', { organization: e.target.value })}
                            className="w-56"
                        >
                            {organizations.map((org) => (
                                <option key={org.id} value={org.id}>
                                    {org.name}
                                </option>
                            ))}
                        </Select>
                    ) : null
                }
            />

            {!payments_available ? (
                <div
                    role="alert"
                    className="mb-6 flex items-start gap-2 rounded-md border border-warning/25 bg-warning-soft p-4 text-sm text-foreground"
                >
                    <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0" aria-hidden="true" />
                    <span>
                        <strong>Payments are not configured.</strong> Set STRIPE_SECRET_KEY and STRIPE_WEBHOOK_SECRET to
                        accept paid checkouts. Free and fully discounted enrolments still work.
                    </span>
                </div>
            ) : null}

            <section aria-labelledby="revenue-heading" className="mb-8">
                <h2 id="revenue-heading" className="sr-only">
                    Revenue
                </h2>
                {revenue.length === 0 ? (
                    <div className="grid gap-4 sm:grid-cols-3">
                        <Stat label="Net revenue" value="—" hint="No payments yet" />
                    </div>
                ) : (
                    <div className="grid gap-4 sm:grid-cols-3">
                        {revenue.map((row) => (
                            <Stat
                                key={row.currency}
                                label={`Net revenue (${row.currency.toUpperCase()})`}
                                value={formatMoney(row.net_cents, row.currency)}
                                hint={`${formatMoney(row.gross_cents, row.currency)} gross · ${formatMoney(row.refunded_cents, row.currency)} refunded · ${row.payments} payments`}
                            />
                        ))}
                    </div>
                )}
            </section>

            <Card className="mb-8">
                <CardHeader>
                    <CardTitle>Payments</CardTitle>
                    <CardDescription>
                        Completed, refunded and disputed purchases of this organisation's courses and bundles.
                    </CardDescription>
                </CardHeader>
                <CardContent className="grid gap-4">
                    <form onSubmit={filter} className="flex flex-wrap items-end gap-3" role="search">
                        <Field label="Search customer" htmlFor="payment-search" className="w-64">
                            <Input
                                id="payment-search"
                                name="search"
                                defaultValue={filters.search ?? ''}
                                placeholder="Name or email"
                            />
                        </Field>
                        <Field label="Status" htmlFor="payment-status" className="w-48">
                            <Select id="payment-status" name="status" defaultValue={filters.status ?? ''}>
                                <option value="">All statuses</option>
                                {statuses.map((status) => (
                                    <option key={status} value={status}>
                                        {status.replace('_', ' ')}
                                    </option>
                                ))}
                            </Select>
                        </Field>
                        <Button type="submit" variant="outline">
                            Filter
                        </Button>
                    </form>

                    {payments.data.length === 0 ? (
                        <EmptyState
                            title="No payments found"
                            description="Payments appear here once learners complete checkout."
                        />
                    ) : (
                        <Table>
                            <caption className="sr-only">Payments</caption>
                            <thead>
                                <tr>
                                    <Th>Order</Th>
                                    <Th>Customer</Th>
                                    <Th>Product</Th>
                                    <Th>Date</Th>
                                    <Th>Status</Th>
                                    <Th className="text-right">Amount</Th>
                                    <Th>
                                        <span className="sr-only">Actions</span>
                                    </Th>
                                </tr>
                            </thead>
                            <tbody>
                                {payments.data.map((payment) => (
                                    <tr key={payment.id}>
                                        <Td>#{payment.id}</Td>
                                        <Td>
                                            <div className="font-medium">{payment.customer}</div>
                                            <div className="text-xs text-muted-foreground">{payment.email}</div>
                                        </Td>
                                        <Td>{payment.product}</Td>
                                        <Td>{formatDate(payment.created_at)}</Td>
                                        <Td>
                                            <PaymentStatusBadge status={payment.status} />
                                            {payment.dispute_status ? (
                                                <div className="mt-1 text-xs text-muted-foreground">
                                                    Dispute: {payment.dispute_status.replace('_', ' ')}
                                                </div>
                                            ) : null}
                                        </Td>
                                        <Td className="text-right tabular-nums">
                                            {formatMoney(payment.amount_cents, payment.currency)}
                                            {payment.refunded_amount_cents > 0 ? (
                                                <div className="text-xs text-muted-foreground">
                                                    −{formatMoney(payment.refunded_amount_cents, payment.currency)}{' '}
                                                    refunded
                                                </div>
                                            ) : null}
                                        </Td>
                                        <Td>
                                            {payment.refundable ? (
                                                refunding === payment.id ? (
                                                    <Form
                                                        action={`/dashboard/commerce/payments/${payment.id}/refunds`}
                                                        method="post"
                                                        options={{ preserveScroll: true }}
                                                        onSuccess={() => setRefunding(null)}
                                                        className="grid min-w-48 gap-2"
                                                    >
                                                        {({ errors, processing }) => (
                                                            <>
                                                                <Field
                                                                    label="Refund amount"
                                                                    htmlFor={`refund-${payment.id}`}
                                                                    error={errors.amount}
                                                                    hint="Empty refunds the remaining balance."
                                                                >
                                                                    <Input
                                                                        id={`refund-${payment.id}`}
                                                                        name="amount"
                                                                        type="number"
                                                                        min="0.01"
                                                                        step="0.01"
                                                                    />
                                                                </Field>
                                                                <div className="flex gap-2">
                                                                    <Button
                                                                        type="submit"
                                                                        size="sm"
                                                                        variant="destructive"
                                                                        disabled={processing}
                                                                    >
                                                                        Refund
                                                                    </Button>
                                                                    <Button
                                                                        size="sm"
                                                                        variant="ghost"
                                                                        onClick={() => setRefunding(null)}
                                                                    >
                                                                        Cancel
                                                                    </Button>
                                                                </div>
                                                            </>
                                                        )}
                                                    </Form>
                                                ) : (
                                                    <Button
                                                        size="sm"
                                                        variant="outline"
                                                        onClick={() => setRefunding(payment.id)}
                                                    >
                                                        Refund…
                                                    </Button>
                                                )
                                            ) : null}
                                        </Td>
                                    </tr>
                                ))}
                            </tbody>
                        </Table>
                    )}

                    {payments.last_page > 1 ? (
                        <nav aria-label="Payments pages" className="flex items-center justify-between text-sm">
                            <span className="text-muted-foreground">
                                Page {payments.current_page} of {payments.last_page}
                            </span>
                            <div className="flex gap-2">
                                {payments.current_page > 1 ? (
                                    <Link
                                        href="/dashboard/commerce"
                                        data={{
                                            organization: organization.id,
                                            status: filters.status ?? undefined,
                                            search: filters.search ?? undefined,
                                            page: payments.current_page - 1,
                                        }}
                                        className="text-primary hover:underline"
                                        preserveScroll
                                    >
                                        Previous
                                    </Link>
                                ) : null}
                                {payments.current_page < payments.last_page ? (
                                    <Link
                                        href="/dashboard/commerce"
                                        data={{
                                            organization: organization.id,
                                            status: filters.status ?? undefined,
                                            search: filters.search ?? undefined,
                                            page: payments.current_page + 1,
                                        }}
                                        className="text-primary hover:underline"
                                        preserveScroll
                                    >
                                        Next
                                    </Link>
                                ) : null}
                            </div>
                        </nav>
                    ) : null}
                </CardContent>
            </Card>

            <div className="grid gap-8 xl:grid-cols-2">
                <Card>
                    <CardHeader className="flex-row items-center justify-between">
                        <div>
                            <CardTitle className="flex items-center gap-2">
                                <BadgePercent className="h-5 w-5 text-gold" aria-hidden="true" />
                                Coupons
                            </CardTitle>
                            <CardDescription>Codes learners enter at checkout.</CardDescription>
                        </div>
                        {editingCoupon === null ? (
                            <Button size="sm" onClick={() => setEditingCoupon('new')}>
                                <Plus className="h-4 w-4" aria-hidden="true" />
                                New coupon
                            </Button>
                        ) : null}
                    </CardHeader>
                    <CardContent className="grid gap-3">
                        {editingCoupon === 'new' ? (
                            <CouponEditor organizationId={organization.id} onDone={() => setEditingCoupon(null)} />
                        ) : null}
                        {coupons.length === 0 && editingCoupon !== 'new' ? (
                            <p className="text-sm text-muted-foreground">No coupons yet.</p>
                        ) : null}
                        {coupons.map((coupon) =>
                            editingCoupon === coupon.id ? (
                                <CouponEditor
                                    key={coupon.id}
                                    organizationId={organization.id}
                                    coupon={coupon}
                                    onDone={() => setEditingCoupon(null)}
                                />
                            ) : (
                                <div
                                    key={coupon.id}
                                    className="flex items-center justify-between gap-3 rounded-md border p-3"
                                >
                                    <div>
                                        <div className="flex items-center gap-2 font-mono font-medium">
                                            {coupon.code}
                                            <Badge variant={coupon.active ? 'success' : 'outline'}>
                                                {coupon.active ? 'Active' : 'Inactive'}
                                            </Badge>
                                        </div>
                                        <p className="text-sm text-muted-foreground">
                                            {coupon.discount_type === 'percent'
                                                ? `${coupon.percent_off ?? 0}% off`
                                                : `${formatMoney(coupon.amount_off_cents ?? 0, coupon.currency)} off`}
                                            {' · '}
                                            {coupon.redemption_count}
                                            {coupon.max_redemptions ? ` / ${coupon.max_redemptions}` : ''} redeemed
                                            {coupon.ends_at ? ` · ends ${formatDate(coupon.ends_at)}` : ''}
                                        </p>
                                    </div>
                                    <div className="flex gap-1">
                                        <Button
                                            size="icon"
                                            variant="ghost"
                                            aria-label={`Edit coupon ${coupon.code}`}
                                            onClick={() => setEditingCoupon(coupon.id)}
                                        >
                                            <Pencil className="h-4 w-4" />
                                        </Button>
                                        <Button
                                            size="icon"
                                            variant="ghost"
                                            aria-label={`Delete coupon ${coupon.code}`}
                                            onClick={() =>
                                                destroy(
                                                    `/dashboard/commerce/coupons/${coupon.id}`,
                                                    `coupon ${coupon.code}`,
                                                )
                                            }
                                        >
                                            <Trash2 className="h-4 w-4" />
                                        </Button>
                                    </div>
                                </div>
                            ),
                        )}
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader className="flex-row items-center justify-between">
                        <div>
                            <CardTitle className="flex items-center gap-2">
                                <Boxes className="h-5 w-5 text-gold" aria-hidden="true" />
                                Bundles
                            </CardTitle>
                            <CardDescription>Sell several courses together for one price.</CardDescription>
                        </div>
                        {editingBundle === null ? (
                            <Button size="sm" onClick={() => setEditingBundle('new')}>
                                <Plus className="h-4 w-4" aria-hidden="true" />
                                New bundle
                            </Button>
                        ) : null}
                    </CardHeader>
                    <CardContent className="grid gap-3">
                        {editingBundle === 'new' ? (
                            <BundleEditor
                                organizationId={organization.id}
                                courses={courses}
                                onDone={() => setEditingBundle(null)}
                            />
                        ) : null}
                        {bundles.length === 0 && editingBundle !== 'new' ? (
                            <p className="text-sm text-muted-foreground">No bundles yet.</p>
                        ) : null}
                        {bundles.map((bundle) =>
                            editingBundle === bundle.id ? (
                                <BundleEditor
                                    key={bundle.id}
                                    organizationId={organization.id}
                                    courses={courses}
                                    bundle={bundle}
                                    onDone={() => setEditingBundle(null)}
                                />
                            ) : (
                                <div
                                    key={bundle.id}
                                    className="flex items-center justify-between gap-3 rounded-md border p-3"
                                >
                                    <div className="min-w-0">
                                        <div className="flex items-center gap-2 font-medium">
                                            {bundle.title}
                                            <Badge variant={bundle.status === 'published' ? 'success' : 'outline'}>
                                                {bundle.status}
                                            </Badge>
                                        </div>
                                        <p className="text-sm text-muted-foreground">
                                            {bundle.course_ids.length} courses ·{' '}
                                            {formatMoney(bundle.price_cents, bundle.currency)}
                                            {bundle.status === 'published' ? (
                                                <>
                                                    {' · '}
                                                    <Link
                                                        href={`/bundles/${organization.slug}/${bundle.slug}`}
                                                        className="text-primary hover:underline"
                                                    >
                                                        Checkout link
                                                    </Link>
                                                </>
                                            ) : null}
                                        </p>
                                    </div>
                                    <div className="flex gap-1">
                                        <Button
                                            size="icon"
                                            variant="ghost"
                                            aria-label={`Edit bundle ${bundle.title}`}
                                            onClick={() => setEditingBundle(bundle.id)}
                                        >
                                            <Pencil className="h-4 w-4" />
                                        </Button>
                                        <Button
                                            size="icon"
                                            variant="ghost"
                                            aria-label={`Delete bundle ${bundle.title}`}
                                            onClick={() =>
                                                destroy(
                                                    `/dashboard/commerce/bundles/${bundle.id}`,
                                                    `bundle ${bundle.title}`,
                                                )
                                            }
                                        >
                                            <Trash2 className="h-4 w-4" />
                                        </Button>
                                    </div>
                                </div>
                            ),
                        )}
                    </CardContent>
                </Card>
            </div>

            <div className="mt-6 grid gap-6 lg:grid-cols-2">
                <PlansPanel organizationId={organization.id} plans={plans} courses={courses} />
                <FunnelsPanel courses={courses} funnels={funnels} />
            </div>
            <div className="mt-6 grid gap-6">
                <AffiliatesPanel organizationId={organization.id} affiliates={affiliates} appUrl={app_url} />
                <EnrollmentEmailPanel organizationId={organization.id} settings={email_settings} />
            </div>
        </AppLayout>
    );
}
