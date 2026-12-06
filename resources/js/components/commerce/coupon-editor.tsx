import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { Button } from '@/components/ui/button';
import { Checkbox, Field, Input, Select } from '@/components/ui/form';

export interface Coupon {
    id: number;
    code: string;
    discount_type: 'percent' | 'amount';
    percent_off: number | null;
    amount_off_cents: number | null;
    currency: string;
    active: boolean;
    starts_at: string | null;
    ends_at: string | null;
    max_redemptions: number | null;
    redemption_count: number;
}

function toLocalInput(value: string | null) {
    if (!value) return '';
    const date = new Date(value);
    const offset = date.getTimezoneOffset() * 60_000;
    return new Date(date.getTime() - offset).toISOString().slice(0, 16);
}

function toTimestamp(value: string) {
    return value ? new Date(value).toISOString().replace(/\.\d{3}Z$/, 'Z') : '';
}

export function CouponEditor({
    organizationId,
    coupon,
    onDone,
}: {
    organizationId: number;
    coupon?: Coupon;
    onDone: () => void;
}) {
    const form = useForm({
        organization_id: organizationId,
        code: coupon?.code ?? '',
        discount_type: coupon?.discount_type ?? 'percent',
        percent_off: coupon?.percent_off?.toString() ?? '',
        amount_off: coupon?.amount_off_cents != null ? (coupon.amount_off_cents / 100).toFixed(2) : '',
        currency: coupon?.currency ?? 'usd',
        active: coupon?.active ?? true,
        starts_at: toLocalInput(coupon?.starts_at ?? null),
        ends_at: toLocalInput(coupon?.ends_at ?? null),
        max_redemptions: coupon?.max_redemptions?.toString() ?? '',
    });
    const id = coupon ? `coupon-${coupon.id}` : 'coupon-new';

    function submit(event: FormEvent) {
        event.preventDefault();
        form.transform((data) => ({
            ...data,
            percent_off: data.discount_type === 'percent' ? data.percent_off : '',
            amount_off: data.discount_type === 'amount' ? data.amount_off : '',
            active: data.active ? '1' : '',
            starts_at: toTimestamp(data.starts_at),
            ends_at: toTimestamp(data.ends_at),
        }));
        const options = { preserveScroll: true, onSuccess: onDone };
        if (coupon) form.put(`/dashboard/commerce/coupons/${coupon.id}`, options);
        else form.post('/dashboard/commerce/coupons', options);
    }

    return (
        <form
            onSubmit={submit}
            className="grid gap-4 rounded-lg border bg-muted/30 p-4 sm:grid-cols-2"
            aria-label={coupon ? `Edit coupon ${coupon.code}` : 'New coupon'}
        >
            <Field label="Code" htmlFor={`${id}-code`} error={form.errors.code}>
                <Input
                    id={`${id}-code`}
                    value={form.data.code}
                    onChange={(e) => form.setData('code', e.target.value.toUpperCase())}
                    required
                />
            </Field>
            <Field label="Discount type" htmlFor={`${id}-type`} error={form.errors.discount_type}>
                <Select
                    id={`${id}-type`}
                    value={form.data.discount_type}
                    onChange={(e) => form.setData('discount_type', e.target.value as 'percent' | 'amount')}
                >
                    <option value="percent">Percentage off</option>
                    <option value="amount">Fixed amount off</option>
                </Select>
            </Field>
            {form.data.discount_type === 'percent' ? (
                <Field label="Percent off" htmlFor={`${id}-percent`} error={form.errors.percent_off}>
                    <Input
                        id={`${id}-percent`}
                        type="number"
                        min={1}
                        max={100}
                        value={form.data.percent_off}
                        onChange={(e) => form.setData('percent_off', e.target.value)}
                    />
                </Field>
            ) : (
                <Field label="Amount off" htmlFor={`${id}-amount`} error={form.errors.amount_off}>
                    <Input
                        id={`${id}-amount`}
                        type="number"
                        min={0}
                        step="0.01"
                        value={form.data.amount_off}
                        onChange={(e) => form.setData('amount_off', e.target.value)}
                    />
                </Field>
            )}
            <Field label="Currency" htmlFor={`${id}-currency`} error={form.errors.currency}>
                <Input
                    id={`${id}-currency`}
                    maxLength={3}
                    value={form.data.currency}
                    onChange={(e) => form.setData('currency', e.target.value.toLowerCase())}
                />
            </Field>
            <Field label="Starts" htmlFor={`${id}-starts`} error={form.errors.starts_at}>
                <Input
                    id={`${id}-starts`}
                    type="datetime-local"
                    value={form.data.starts_at}
                    onChange={(e) => form.setData('starts_at', e.target.value)}
                />
            </Field>
            <Field label="Ends" htmlFor={`${id}-ends`} error={form.errors.ends_at}>
                <Input
                    id={`${id}-ends`}
                    type="datetime-local"
                    value={form.data.ends_at}
                    onChange={(e) => form.setData('ends_at', e.target.value)}
                />
            </Field>
            <Field
                label="Max redemptions"
                htmlFor={`${id}-max`}
                error={form.errors.max_redemptions}
                hint="Leave empty for unlimited."
            >
                <Input
                    id={`${id}-max`}
                    type="number"
                    min={1}
                    value={form.data.max_redemptions}
                    onChange={(e) => form.setData('max_redemptions', e.target.value)}
                />
            </Field>
            <div className="flex items-end">
                <Checkbox
                    label="Active"
                    checked={form.data.active}
                    onChange={(e) => form.setData('active', e.target.checked)}
                />
            </div>
            <div className="flex gap-2 sm:col-span-2">
                <Button type="submit" disabled={form.processing}>
                    {coupon ? 'Save coupon' : 'Create coupon'}
                </Button>
                <Button variant="ghost" onClick={onDone}>
                    Cancel
                </Button>
            </div>
        </form>
    );
}
