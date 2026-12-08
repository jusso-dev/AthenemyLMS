import { Form, Link, router } from '@inertiajs/react';
import { Download, Search } from 'lucide-react';
import { useState } from 'react';

import {
    ActivityShell,
    Comments,
    StarRating,
    type ActivityRef,
    type CourseRef,
    type Frame,
} from '@/components/collaboration/shell';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, InputError, Select, Textarea } from '@/components/ui/form';
import { Table, Td, Th } from '@/components/ui/misc';
import { useT } from '@/i18n';
import { formatDate } from '@/lib/utils';

interface FieldDef {
    id: number;
    name: string;
    kind: string;
    description: string | null;
    required: boolean;
    options: string[];
}

interface Value {
    field_id: number;
    kind: string;
    text: string;
    url?: string;
}

interface Entry {
    id: number;
    author: string | null;
    mine: boolean;
    approved: boolean;
    created_at: string;
    values: Value[];
    rating: { average: number; count: number } | null;
    my_rating: number | null;
    comments: { id: number; author: string | null; body: string; created_at: string }[];
}

interface Props {
    course: CourseRef;
    activity: ActivityRef;
    settings: { allow_comments: boolean; allow_ratings: boolean; approval_required: boolean };
    fields: FieldDef[];
    columns: number[];
    entries: Entry[];
    single: boolean;
    filters: { search: string | null; entry: number | null };
    can_add: boolean;
    export_url: string | null;
    frame: Frame;
}

function Cell({ value }: { value: Value | undefined }) {
    if (!value || !value.text) return <span className="text-muted-foreground">—</span>;
    if (value.kind === 'image' && value.url) {
        return <img src={value.url} alt={value.text} className="max-h-32 rounded border" loading="lazy" />;
    }
    if ((value.kind === 'file' || value.kind === 'url') && value.url) {
        return (
            <a
                href={value.url}
                className="text-primary underline-offset-4 hover:underline"
                rel="noopener noreferrer nofollow"
                target={value.kind === 'url' ? '_blank' : undefined}
            >
                {value.text}
            </a>
        );
    }
    return <span className="whitespace-pre-line">{value.text}</span>;
}

export default function Database(props: Props) {
    const t = useT();
    const { course, activity, settings, fields, columns, entries, single, filters, can_add, export_url, frame } = props;
    const [search, setSearch] = useState(filters.search ?? '');
    const base = activity.learner_url;
    const shown = columns
        .map((id) => fields.find((field) => field.id === id))
        .filter((field): field is FieldDef => !!field);
    const actions = (entry: Entry) => (
        <div className="flex flex-wrap items-center gap-2">
            {settings.allow_ratings && !entry.mine && entry.approved ? (
                <StarRating
                    value={entry.my_rating}
                    label={t('collaboration.rate_entry', { title: `#${entry.id}` })}
                    onRate={(rating) =>
                        router.post(`${base}/entries/${entry.id}/ratings`, { rating }, { preserveScroll: true })
                    }
                />
            ) : null}
            {frame.manage ? (
                <Button
                    size="sm"
                    variant="outline"
                    onClick={() =>
                        router.put(
                            `${base}/entries/${entry.id}/approval`,
                            { approved: !entry.approved },
                            { preserveScroll: true },
                        )
                    }
                >
                    {entry.approved ? t('collaboration.unapprove') : t('collaboration.approve')}
                    <span className="sr-only"> #{entry.id}</span>
                </Button>
            ) : null}
            {entry.mine || frame.manage ? (
                <Button
                    size="sm"
                    variant="ghost"
                    onClick={() => {
                        if (window.confirm(t('collaboration.confirm_delete'))) {
                            router.delete(`${base}/entries/${entry.id}`, { preserveScroll: true });
                        }
                    }}
                >
                    {t('collaboration.delete')}
                    <span className="sr-only"> #{entry.id}</span>
                </Button>
            ) : null}
        </div>
    );

    return (
        <ActivityShell
            course={course}
            activity={activity}
            frame={frame}
            actions={
                export_url ? (
                    <a
                        href={export_url}
                        className="inline-flex h-8 items-center gap-1 rounded-md border px-3 text-xs hover:bg-muted"
                    >
                        <Download className="h-3 w-3" aria-hidden="true" /> CSV
                    </a>
                ) : null
            }
        >
            <div className="grid gap-6">
                {single ? (
                    <Link href={base} className="text-sm text-primary underline-offset-4 hover:underline">
                        {t('collaboration.database.back_to_list')}
                    </Link>
                ) : (
                    <form
                        role="search"
                        className="flex gap-2"
                        onSubmit={(event) => {
                            event.preventDefault();
                            router.get(base, search ? { search } : {}, { preserveScroll: true });
                        }}
                    >
                        <label className="relative flex-1">
                            <span className="sr-only">{t('collaboration.database.search')}</span>
                            <Search
                                className="absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-muted-foreground"
                                aria-hidden="true"
                            />
                            <Input
                                value={search}
                                onChange={(event) => setSearch(event.target.value)}
                                placeholder={t('collaboration.database.search')}
                                className="pl-9"
                            />
                        </label>
                        <Button type="submit" variant="outline">
                            {t('collaboration.search')}
                        </Button>
                    </form>
                )}

                {entries.length === 0 ? (
                    <p className="text-sm text-muted-foreground">{t('collaboration.database.empty')}</p>
                ) : single ? (
                    entries.map((entry) => (
                        <Card key={entry.id}>
                            <CardHeader>
                                <CardTitle className="flex flex-wrap items-center gap-2 text-base">
                                    {t('collaboration.database.entry', { id: entry.id })}
                                    {!entry.approved ? (
                                        <Badge variant="warning">{t('collaboration.pending_approval')}</Badge>
                                    ) : null}
                                </CardTitle>
                                <p className="text-xs text-muted-foreground">
                                    {entry.author ? t('collaboration.by', { name: entry.author }) : null} ·{' '}
                                    {formatDate(entry.created_at)}
                                    {settings.allow_ratings && entry.rating
                                        ? ` · ${t('collaboration.rating_summary', { average: entry.rating.average.toFixed(1), count: entry.rating.count })}`
                                        : ''}
                                </p>
                            </CardHeader>
                            <CardContent className="grid gap-4">
                                <dl className="grid gap-3 sm:grid-cols-[180px_1fr]">
                                    {shown.map((field) => (
                                        <div key={field.id} className="contents">
                                            <dt className="text-sm font-medium text-muted-foreground">{field.name}</dt>
                                            <dd className="text-sm">
                                                <Cell
                                                    value={entry.values.find((value) => value.field_id === field.id)}
                                                />
                                            </dd>
                                        </div>
                                    ))}
                                </dl>
                                {actions(entry)}
                                {settings.allow_comments && entry.approved ? (
                                    <Comments
                                        action={`${base}/entries/${entry.id}/comments`}
                                        comments={entry.comments}
                                        label={`#${entry.id}`}
                                    />
                                ) : null}
                            </CardContent>
                        </Card>
                    ))
                ) : (
                    <Table aria-label={activity.title}>
                        <thead>
                            <tr>
                                {shown.map((field) => (
                                    <Th key={field.id}>{field.name}</Th>
                                ))}
                                <Th>{t('collaboration.database.added_by')}</Th>
                                <Th>
                                    <span className="sr-only">{t('collaboration.actions')}</span>
                                </Th>
                            </tr>
                        </thead>
                        <tbody>
                            {entries.map((entry) => (
                                <tr key={entry.id}>
                                    {shown.map((field) => (
                                        <Td key={field.id}>
                                            <Cell value={entry.values.find((value) => value.field_id === field.id)} />
                                        </Td>
                                    ))}
                                    <Td className="text-xs text-muted-foreground">
                                        {entry.author}
                                        {!entry.approved ? (
                                            <Badge variant="warning" className="ml-1">
                                                {t('collaboration.pending_approval')}
                                            </Badge>
                                        ) : null}
                                    </Td>
                                    <Td>
                                        <Link
                                            href={`${base}?entry=${entry.id}`}
                                            className="text-sm text-primary underline-offset-4 hover:underline"
                                        >
                                            {t('collaboration.database.open')}
                                            <span className="sr-only">
                                                {' '}
                                                {t('collaboration.database.entry', { id: entry.id })}
                                            </span>
                                        </Link>
                                    </Td>
                                </tr>
                            ))}
                        </tbody>
                    </Table>
                )}

                {can_add && !single ? (
                    <Card>
                        <CardHeader>
                            <CardTitle className="text-base">{t('collaboration.database.add')}</CardTitle>
                            {settings.approval_required && !frame.manage ? (
                                <p className="text-xs text-muted-foreground">
                                    {t('collaboration.database.needs_approval')}
                                </p>
                            ) : null}
                        </CardHeader>
                        <CardContent>
                            <Form
                                action={`${base}/entries`}
                                method="post"
                                className="grid gap-4"
                                resetOnSuccess
                                options={{ preserveScroll: true }}
                            >
                                {({ errors, processing }) => (
                                    <>
                                        {fields.map((field) => {
                                            const id = `field-${field.id}`;
                                            const error =
                                                (errors as Record<string, string>)[`fields.${field.id}`] ??
                                                (errors as Record<string, string>)[`files.${field.id}`];
                                            const name = `fields[${field.id}]`;
                                            const label = field.required ? `${field.name} *` : field.name;
                                            if (field.kind === 'checkbox') {
                                                return (
                                                    <label key={field.id} className="flex items-center gap-2 text-sm">
                                                        <input type="checkbox" name={name} value="1" /> {field.name}
                                                    </label>
                                                );
                                            }
                                            return (
                                                <Field
                                                    key={field.id}
                                                    label={label}
                                                    htmlFor={id}
                                                    error={error}
                                                    hint={field.description ?? undefined}
                                                >
                                                    {field.kind === 'textarea' ? (
                                                        <Textarea
                                                            id={id}
                                                            name={name}
                                                            rows={4}
                                                            required={field.required}
                                                        />
                                                    ) : field.kind === 'menu' ? (
                                                        <Select
                                                            id={id}
                                                            name={name}
                                                            required={field.required}
                                                            defaultValue=""
                                                        >
                                                            <option value="">
                                                                {t('collaboration.database.choose')}
                                                            </option>
                                                            {field.options.map((option) => (
                                                                <option key={option} value={option}>
                                                                    {option}
                                                                </option>
                                                            ))}
                                                        </Select>
                                                    ) : field.kind === 'file' || field.kind === 'image' ? (
                                                        <Input
                                                            id={id}
                                                            name={`files[${field.id}]`}
                                                            type="file"
                                                            accept={
                                                                field.kind === 'image'
                                                                    ? 'image/png,image/jpeg,image/gif,image/webp'
                                                                    : undefined
                                                            }
                                                            required={field.required}
                                                        />
                                                    ) : (
                                                        <Input
                                                            id={id}
                                                            name={name}
                                                            type={
                                                                field.kind === 'number'
                                                                    ? 'number'
                                                                    : field.kind === 'date'
                                                                      ? 'date'
                                                                      : field.kind === 'url'
                                                                        ? 'url'
                                                                        : 'text'
                                                            }
                                                            step={field.kind === 'number' ? 'any' : undefined}
                                                            required={field.required}
                                                        />
                                                    )}
                                                </Field>
                                            );
                                        })}
                                        <InputError message={errors.fields} />
                                        <div>
                                            <Button type="submit" disabled={processing}>
                                                {t('collaboration.database.add')}
                                            </Button>
                                        </div>
                                    </>
                                )}
                            </Form>
                        </CardContent>
                    </Card>
                ) : null}
            </div>
        </ActivityShell>
    );
}
