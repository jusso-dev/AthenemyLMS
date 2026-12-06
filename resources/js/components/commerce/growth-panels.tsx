import { Form } from '@inertiajs/react';
import { Mail, Megaphone, Pencil, Plus, Repeat, Users } from 'lucide-react';
import { useState } from 'react';

import type { CourseOption } from '@/components/commerce/bundle-editor';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input, InputError, Select, Textarea } from '@/components/ui/form';
import { EmptyState, Table, Td, Th } from '@/components/ui/misc';
import { formatMoney } from '@/lib/utils';

export interface Plan {
    id: number;
    slug: string;
    title: string;
    description: string | null;
    price_cents: number;
    currency: string;
    interval: 'month' | 'year';
    all_courses: boolean;
    status: 'draft' | 'published' | 'archived';
    course_ids: number[];
    subscribers: number;
}

export interface AffiliateRow {
    id: number;
    name: string;
    email: string | null;
    code: string;
    commission_percent: number;
    active: boolean;
    conversions: number;
    revenue_cents: number;
    commission_cents: number;
}

export interface Funnel {
    course_id: number;
    bump_course_id: number | null;
    bump_price_cents: number | null;
    bump_headline: string | null;
    upsell_course_id: number | null;
    upsell_price_cents: number | null;
    upsell_headline: string | null;
}

export interface EmailSettings {
    enrollment_emails_enabled: boolean;
    automation_sends_welcome: boolean;
}

function major(cents: number | null | undefined) {
    return cents == null ? '' : (cents / 100).toFixed(2);
}

export function PlansPanel({
    organizationId,
    plans,
    courses,
}: {
    organizationId: number;
    plans: Plan[];
    courses: CourseOption[];
}) {
    const [editing, setEditing] = useState<number | 'new' | null>(null);

    return (
        <Card>
            <CardHeader className="flex-row items-center justify-between">
                <div>
                    <CardTitle className="flex items-center gap-2">
                        <Repeat className="h-4 w-4 text-gold" aria-hidden="true" /> Subscription plans
                    </CardTitle>
                    <CardDescription>Recurring access to a set of courses, or every course.</CardDescription>
                </div>
                <Button size="sm" variant="outline" onClick={() => setEditing('new')}>
                    <Plus className="h-4 w-4" aria-hidden="true" /> New plan
                </Button>
            </CardHeader>
            <CardContent className="grid gap-3">
                {editing === 'new' ? (
                    <PlanEditor organizationId={organizationId} courses={courses} onDone={() => setEditing(null)} />
                ) : null}
                {plans.length === 0 && editing !== 'new' ? (
                    <EmptyState
                        icon={<Repeat className="h-8 w-8" />}
                        title="No plans yet"
                        description="Offer a monthly or yearly membership."
                    />
                ) : null}
                {plans.map((plan) =>
                    editing === plan.id ? (
                        <PlanEditor
                            key={plan.id}
                            organizationId={organizationId}
                            courses={courses}
                            plan={plan}
                            onDone={() => setEditing(null)}
                        />
                    ) : (
                        <div key={plan.id} className="flex items-center justify-between gap-3 rounded-md border p-3">
                            <div className="grid gap-1 text-sm">
                                <div className="flex items-center gap-2 font-medium">
                                    {plan.title}
                                    <Badge variant={plan.status === 'published' ? 'success' : 'secondary'}>
                                        {plan.status}
                                    </Badge>
                                </div>
                                <span className="text-muted-foreground">
                                    {formatMoney(plan.price_cents, plan.currency)} / {plan.interval} ·{' '}
                                    {plan.all_courses ? 'every course' : `${plan.course_ids.length} course(s)`} ·{' '}
                                    {plan.subscribers} subscriber(s)
                                </span>
                                <code className="text-xs text-muted-foreground">/subscriptions/{plan.slug}</code>
                            </div>
                            <Button
                                size="icon"
                                variant="ghost"
                                aria-label={`Edit ${plan.title}`}
                                onClick={() => setEditing(plan.id)}
                            >
                                <Pencil className="h-4 w-4" />
                            </Button>
                        </div>
                    ),
                )}
            </CardContent>
        </Card>
    );
}

function PlanEditor({
    organizationId,
    courses,
    plan,
    onDone,
}: {
    organizationId: number;
    courses: CourseOption[];
    plan?: Plan;
    onDone: () => void;
}) {
    const [allCourses, setAllCourses] = useState(plan?.all_courses ?? false);
    const prefix = `plan-${plan?.id ?? 'new'}`;

    return (
        <Form
            action={plan ? `/dashboard/commerce/plans/${plan.id}` : '/dashboard/commerce/plans'}
            method={plan ? 'put' : 'post'}
            className="grid gap-3 rounded-md border p-3"
            onSuccess={onDone}
            options={{ preserveScroll: true }}
        >
            {({ errors, processing }) => (
                <>
                    <input type="hidden" name="organization_id" value={organizationId} />
                    <Field label="Plan name" htmlFor={`${prefix}-title`} error={errors.title}>
                        <Input id={`${prefix}-title`} name="title" defaultValue={plan?.title} required />
                    </Field>
                    <Field label="Description" htmlFor={`${prefix}-description`} error={errors.description}>
                        <Textarea
                            id={`${prefix}-description`}
                            name="description"
                            defaultValue={plan?.description ?? ''}
                        />
                    </Field>
                    <div className="grid gap-3 sm:grid-cols-4">
                        <Field label="Price" htmlFor={`${prefix}-price`} error={errors.price}>
                            <Input
                                id={`${prefix}-price`}
                                name="price"
                                inputMode="decimal"
                                defaultValue={major(plan?.price_cents)}
                                required
                            />
                        </Field>
                        <Field label="Currency" htmlFor={`${prefix}-currency`} error={errors.currency}>
                            <Input
                                id={`${prefix}-currency`}
                                name="currency"
                                defaultValue={plan?.currency ?? 'usd'}
                                maxLength={3}
                            />
                        </Field>
                        <Field label="Billed every" htmlFor={`${prefix}-interval`} error={errors.interval}>
                            <Select id={`${prefix}-interval`} name="interval" defaultValue={plan?.interval ?? 'month'}>
                                <option value="month">Month</option>
                                <option value="year">Year</option>
                            </Select>
                        </Field>
                        <Field label="Status" htmlFor={`${prefix}-status`} error={errors.status}>
                            <Select id={`${prefix}-status`} name="status" defaultValue={plan?.status ?? 'draft'}>
                                <option value="draft">Draft</option>
                                <option value="published">Published</option>
                                <option value="archived">Archived</option>
                            </Select>
                        </Field>
                    </div>
                    <Checkbox
                        name="all_courses"
                        value="1"
                        checked={allCourses}
                        onChange={(event) => setAllCourses(event.target.checked)}
                        label="Unlock every published course in this organisation"
                    />
                    {!allCourses ? (
                        <fieldset className="grid gap-1">
                            <legend className="mb-1 text-sm font-medium">Courses included</legend>
                            {courses.map((course) => (
                                <Checkbox
                                    key={course.id}
                                    name="course_ids[]"
                                    value={course.id}
                                    defaultChecked={plan?.course_ids.includes(course.id)}
                                    label={course.title}
                                />
                            ))}
                            <InputError message={errors.course_ids} />
                        </fieldset>
                    ) : null}
                    <div className="flex gap-2">
                        <Button type="submit" disabled={processing}>
                            {plan ? 'Save plan' : 'Create plan'}
                        </Button>
                        <Button variant="ghost" onClick={onDone}>
                            Cancel
                        </Button>
                    </div>
                </>
            )}
        </Form>
    );
}

export function AffiliatesPanel({
    organizationId,
    affiliates,
    appUrl,
}: {
    organizationId: number;
    affiliates: AffiliateRow[];
    appUrl: string;
}) {
    const [editing, setEditing] = useState<number | 'new' | null>(null);
    const current = affiliates.find((affiliate) => affiliate.id === editing);

    return (
        <Card>
            <CardHeader className="flex-row items-center justify-between">
                <div>
                    <CardTitle className="flex items-center gap-2">
                        <Users className="h-4 w-4 text-gold" aria-hidden="true" /> Affiliates
                    </CardTitle>
                    <CardDescription>
                        Partners share <code>?ref=CODE</code> links; paid sales within 30 days earn commission. Refunded
                        sales earn nothing. Payouts are manual.
                    </CardDescription>
                </div>
                <Button size="sm" variant="outline" onClick={() => setEditing('new')}>
                    <Plus className="h-4 w-4" aria-hidden="true" /> New affiliate
                </Button>
            </CardHeader>
            <CardContent className="grid gap-3">
                {editing !== null ? (
                    <Form
                        action={
                            current ? `/dashboard/commerce/affiliates/${current.id}` : '/dashboard/commerce/affiliates'
                        }
                        method={current ? 'put' : 'post'}
                        className="grid gap-3 rounded-md border p-3 sm:grid-cols-2"
                        onSuccess={() => setEditing(null)}
                        options={{ preserveScroll: true }}
                    >
                        {({ errors, processing }) => (
                            <>
                                <input type="hidden" name="organization_id" value={organizationId} />
                                <Field label="Partner name" htmlFor="affiliate-name" error={errors.name}>
                                    <Input id="affiliate-name" name="name" defaultValue={current?.name} required />
                                </Field>
                                <Field label="Partner email" htmlFor="affiliate-email" error={errors.email}>
                                    <Input
                                        id="affiliate-email"
                                        name="email"
                                        type="email"
                                        defaultValue={current?.email ?? ''}
                                    />
                                </Field>
                                <Field label="Referral code" htmlFor="affiliate-code" error={errors.code}>
                                    <Input id="affiliate-code" name="code" defaultValue={current?.code} required />
                                </Field>
                                <Field
                                    label="Commission %"
                                    htmlFor="affiliate-commission"
                                    error={errors.commission_percent}
                                >
                                    <Input
                                        id="affiliate-commission"
                                        name="commission_percent"
                                        type="number"
                                        min={0}
                                        max={100}
                                        defaultValue={current?.commission_percent ?? 20}
                                    />
                                </Field>
                                <Checkbox
                                    name="active"
                                    value="1"
                                    defaultChecked={current?.active ?? true}
                                    label="Active"
                                />
                                <div className="flex gap-2 sm:col-span-2">
                                    <Button type="submit" disabled={processing}>
                                        {current ? 'Save affiliate' : 'Create affiliate'}
                                    </Button>
                                    <Button variant="ghost" onClick={() => setEditing(null)}>
                                        Cancel
                                    </Button>
                                </div>
                            </>
                        )}
                    </Form>
                ) : null}
                {affiliates.length === 0 ? (
                    <p className="text-sm text-muted-foreground">No affiliates yet.</p>
                ) : (
                    <Table>
                        <caption className="sr-only">Affiliate report</caption>
                        <thead>
                            <tr>
                                <Th>Partner</Th>
                                <Th>Link</Th>
                                <Th className="text-right">Sales</Th>
                                <Th className="text-right">Revenue</Th>
                                <Th className="text-right">Commission owed</Th>
                                <Th>
                                    <span className="sr-only">Actions</span>
                                </Th>
                            </tr>
                        </thead>
                        <tbody>
                            {affiliates.map((affiliate) => (
                                <tr key={affiliate.id}>
                                    <Td>
                                        <div className="font-medium">{affiliate.name}</div>
                                        <div className="text-xs text-muted-foreground">
                                            {affiliate.commission_percent}% · {affiliate.active ? 'active' : 'paused'}
                                        </div>
                                    </Td>
                                    <Td>
                                        <code className="text-xs">
                                            {appUrl}/courses?ref={affiliate.code}
                                        </code>
                                    </Td>
                                    <Td className="text-right tabular-nums">{affiliate.conversions}</Td>
                                    <Td className="text-right tabular-nums">{formatMoney(affiliate.revenue_cents)}</Td>
                                    <Td className="text-right tabular-nums">
                                        {formatMoney(affiliate.commission_cents)}
                                    </Td>
                                    <Td>
                                        <Button
                                            size="icon"
                                            variant="ghost"
                                            aria-label={`Edit ${affiliate.name}`}
                                            onClick={() => setEditing(affiliate.id)}
                                        >
                                            <Pencil className="h-4 w-4" />
                                        </Button>
                                    </Td>
                                </tr>
                            ))}
                        </tbody>
                    </Table>
                )}
            </CardContent>
        </Card>
    );
}

export function FunnelsPanel({ courses, funnels }: { courses: CourseOption[]; funnels: Funnel[] }) {
    const [courseId, setCourseId] = useState<number | null>(courses[0]?.id ?? null);
    const funnel = funnels.find((item) => item.course_id === courseId);
    const others = courses.filter((course) => course.id !== courseId);

    return (
        <Card>
            <CardHeader>
                <CardTitle className="flex items-center gap-2">
                    <Megaphone className="h-4 w-4 text-gold" aria-hidden="true" /> Checkout offers
                </CardTitle>
                <CardDescription>
                    An order bump is an optional add-on at checkout; an upsell is offered once the purchase is paid.
                </CardDescription>
            </CardHeader>
            <CardContent>
                {courses.length < 2 ? (
                    <p className="text-sm text-muted-foreground">Offers need at least two courses.</p>
                ) : (
                    <Form
                        key={courseId ?? 'none'}
                        action="/dashboard/commerce/funnels"
                        method="put"
                        className="grid gap-3"
                        options={{ preserveScroll: true }}
                    >
                        {({ errors, processing }) => (
                            <>
                                <Field label="When buying" htmlFor="funnel-course" error={errors.course_id}>
                                    <Select
                                        id="funnel-course"
                                        name="course_id"
                                        value={courseId ?? ''}
                                        onChange={(event) => setCourseId(Number(event.target.value))}
                                    >
                                        {courses.map((course) => (
                                            <option key={course.id} value={course.id}>
                                                {course.title}
                                            </option>
                                        ))}
                                    </Select>
                                </Field>
                                <div className="grid gap-3 sm:grid-cols-3">
                                    <Field
                                        label="Order bump course"
                                        htmlFor="bump-course"
                                        error={errors.bump_course_id}
                                    >
                                        <Select
                                            id="bump-course"
                                            name="bump_course_id"
                                            defaultValue={funnel?.bump_course_id ?? ''}
                                        >
                                            <option value="">No order bump</option>
                                            {others.map((course) => (
                                                <option key={course.id} value={course.id}>
                                                    {course.title}
                                                </option>
                                            ))}
                                        </Select>
                                    </Field>
                                    <Field label="Bump price" htmlFor="bump-price" error={errors.bump_price}>
                                        <Input
                                            id="bump-price"
                                            name="bump_price"
                                            inputMode="decimal"
                                            defaultValue={major(funnel?.bump_price_cents)}
                                            placeholder="Course price"
                                        />
                                    </Field>
                                    <Field label="Bump headline" htmlFor="bump-headline" error={errors.bump_headline}>
                                        <Input
                                            id="bump-headline"
                                            name="bump_headline"
                                            defaultValue={funnel?.bump_headline ?? ''}
                                        />
                                    </Field>
                                    <Field
                                        label="Upsell course"
                                        htmlFor="upsell-course"
                                        error={errors.upsell_course_id}
                                    >
                                        <Select
                                            id="upsell-course"
                                            name="upsell_course_id"
                                            defaultValue={funnel?.upsell_course_id ?? ''}
                                        >
                                            <option value="">No upsell</option>
                                            {others.map((course) => (
                                                <option key={course.id} value={course.id}>
                                                    {course.title}
                                                </option>
                                            ))}
                                        </Select>
                                    </Field>
                                    <Field label="Upsell price" htmlFor="upsell-price" error={errors.upsell_price}>
                                        <Input
                                            id="upsell-price"
                                            name="upsell_price"
                                            inputMode="decimal"
                                            defaultValue={major(funnel?.upsell_price_cents)}
                                            placeholder="Course price"
                                        />
                                    </Field>
                                    <Field
                                        label="Upsell headline"
                                        htmlFor="upsell-headline"
                                        error={errors.upsell_headline}
                                    >
                                        <Input
                                            id="upsell-headline"
                                            name="upsell_headline"
                                            defaultValue={funnel?.upsell_headline ?? ''}
                                        />
                                    </Field>
                                </div>
                                <div>
                                    <Button type="submit" disabled={processing}>
                                        Save offers
                                    </Button>
                                </div>
                            </>
                        )}
                    </Form>
                )}
            </CardContent>
        </Card>
    );
}

export function EnrollmentEmailPanel({
    organizationId,
    settings,
}: {
    organizationId: number;
    settings: EmailSettings;
}) {
    return (
        <Card>
            <CardHeader>
                <CardTitle className="flex items-center gap-2">
                    <Mail className="h-4 w-4 text-gold" aria-hidden="true" /> Enrolment emails
                </CardTitle>
                <CardDescription>
                    Learners get one "you're enrolled" email per purchase or free enrolment.
                </CardDescription>
            </CardHeader>
            <CardContent>
                {settings.automation_sends_welcome ? (
                    <p role="status" className="mb-3 text-sm text-muted-foreground">
                        An enabled automation emails learners when they enrol, so the built-in email is skipped to avoid
                        duplicates.
                    </p>
                ) : null}
                <Form
                    action="/dashboard/commerce/email-settings"
                    method="put"
                    className="flex flex-wrap items-center gap-3"
                    options={{ preserveScroll: true }}
                >
                    {({ processing }) => (
                        <>
                            <input type="hidden" name="organization_id" value={organizationId} />
                            <Checkbox
                                name="enrollment_emails_enabled"
                                value="1"
                                defaultChecked={settings.enrollment_emails_enabled}
                                label="Send the built-in enrolment confirmation"
                            />
                            <Button type="submit" size="sm" variant="outline" disabled={processing}>
                                Save
                            </Button>
                        </>
                    )}
                </Form>
            </CardContent>
        </Card>
    );
}
