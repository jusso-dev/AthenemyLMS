import { Form, router } from '@inertiajs/react';
import { Search } from 'lucide-react';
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
import { Field, Input, Textarea } from '@/components/ui/form';
import { useT } from '@/i18n';

interface Entry {
    id: number;
    concept: string;
    html: string;
    definition: string;
    aliases: string[];
    category_ids: number[];
    author: string | null;
    mine: boolean;
    approved: boolean;
    rating: { average: number; count: number } | null;
    my_rating: number | null;
    comments: { id: number; author: string | null; body: string; created_at: string }[];
}

interface Props {
    course: CourseRef;
    activity: ActivityRef;
    settings: { allow_ratings: boolean; allow_comments: boolean; approval_required: boolean; can_add: boolean };
    entries: Entry[];
    letters: { letter: string; count: number }[];
    categories: { id: number; name: string }[];
    filters: { search: string | null; letter: string | null; category: number | null; entry: number | null };
    total: number;
    frame: Frame;
}

export default function Glossary({
    course,
    activity,
    settings,
    entries,
    letters,
    categories,
    filters,
    total,
    frame,
}: Props) {
    const t = useT();
    const [search, setSearch] = useState(filters.search ?? '');
    const [editing, setEditing] = useState<number | null>(null);
    const base = activity.learner_url;
    const visit = (params: Record<string, string | number | null>) =>
        router.get(
            base,
            Object.fromEntries(Object.entries(params).filter(([, value]) => value !== null && value !== '')),
            {
                preserveScroll: true,
            },
        );

    return (
        <ActivityShell course={course} activity={activity} frame={frame}>
            <div className="grid gap-6">
                <form
                    role="search"
                    className="flex gap-2"
                    onSubmit={(event) => {
                        event.preventDefault();
                        visit({ search });
                    }}
                >
                    <label className="relative flex-1">
                        <span className="sr-only">{t('collaboration.glossary.search')}</span>
                        <Search
                            className="absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-muted-foreground"
                            aria-hidden="true"
                        />
                        <Input
                            value={search}
                            onChange={(event) => setSearch(event.target.value)}
                            placeholder={t('collaboration.glossary.search')}
                            className="pl-9"
                        />
                    </label>
                    <Button type="submit" variant="outline">
                        {t('collaboration.search')}
                    </Button>
                </form>

                <nav aria-label={t('collaboration.glossary.browse')} className="flex flex-wrap gap-1">
                    <button
                        type="button"
                        onClick={() => visit({})}
                        aria-current={!filters.letter && !filters.category && !filters.search ? 'true' : undefined}
                        className="rounded border px-2 py-1 text-xs hover:bg-muted aria-[current]:border-gold aria-[current]:bg-accent"
                    >
                        {t('collaboration.glossary.all', { count: total })}
                    </button>
                    {letters.map((letter) => (
                        <button
                            key={letter.letter}
                            type="button"
                            onClick={() => visit({ letter: letter.letter })}
                            aria-current={filters.letter === letter.letter ? 'true' : undefined}
                            aria-label={t('collaboration.glossary.letter', {
                                letter: letter.letter,
                                count: letter.count,
                            })}
                            className="min-w-8 rounded border px-2 py-1 text-xs hover:bg-muted aria-[current]:border-gold aria-[current]:bg-accent"
                        >
                            {letter.letter}
                        </button>
                    ))}
                    {categories.map((category) => (
                        <button
                            key={category.id}
                            type="button"
                            onClick={() => visit({ category: category.id })}
                            aria-current={filters.category === category.id ? 'true' : undefined}
                            className="rounded-full border px-3 py-1 text-xs hover:bg-muted aria-[current]:border-gold aria-[current]:bg-accent"
                        >
                            {category.name}
                        </button>
                    ))}
                </nav>

                {entries.length === 0 ? (
                    <p className="text-sm text-muted-foreground">{t('collaboration.glossary.empty')}</p>
                ) : (
                    <dl className="grid gap-4">
                        {entries.map((entry) => (
                            <div key={entry.id} id={`entry-${entry.id}`} className="rounded-lg border bg-card p-4">
                                <dt className="flex flex-wrap items-center gap-2">
                                    <span className="text-lg font-semibold">{entry.concept}</span>
                                    {!entry.approved ? (
                                        <Badge variant="warning">{t('collaboration.pending_approval')}</Badge>
                                    ) : null}
                                    {entry.aliases.length > 0 ? (
                                        <span className="text-xs text-muted-foreground">
                                            {t('collaboration.glossary.also', { aliases: entry.aliases.join(', ') })}
                                        </span>
                                    ) : null}
                                </dt>
                                <dd className="mt-2 grid gap-3">
                                    {editing === entry.id ? (
                                        <EntryForm
                                            action={`${base}/entries/${entry.id}`}
                                            method="put"
                                            entry={entry}
                                            categories={categories}
                                            onDone={() => setEditing(null)}
                                        />
                                    ) : (
                                        <div
                                            className="prose-lesson max-w-none text-sm"
                                            dangerouslySetInnerHTML={{ __html: entry.html }}
                                        />
                                    )}
                                    <div className="flex flex-wrap items-center gap-3 text-xs text-muted-foreground">
                                        {entry.author ? (
                                            <span>{t('collaboration.by', { name: entry.author })}</span>
                                        ) : null}
                                        {settings.allow_ratings && entry.rating ? (
                                            <span>
                                                {t('collaboration.rating_summary', {
                                                    average: entry.rating.average.toFixed(1),
                                                    count: entry.rating.count,
                                                })}
                                            </span>
                                        ) : null}
                                    </div>
                                    <div className="flex flex-wrap items-center gap-2">
                                        {settings.allow_ratings && !entry.mine && entry.approved ? (
                                            <StarRating
                                                value={entry.my_rating}
                                                label={t('collaboration.rate_entry', { title: entry.concept })}
                                                onRate={(rating) =>
                                                    router.post(
                                                        `${base}/entries/${entry.id}/ratings`,
                                                        { rating },
                                                        { preserveScroll: true },
                                                    )
                                                }
                                            />
                                        ) : null}
                                        {entry.mine || frame.manage ? (
                                            <>
                                                <Button size="sm" variant="ghost" onClick={() => setEditing(entry.id)}>
                                                    {t('collaboration.edit')}
                                                    <span className="sr-only"> {entry.concept}</span>
                                                </Button>
                                                <Button
                                                    size="sm"
                                                    variant="ghost"
                                                    onClick={() => {
                                                        if (window.confirm(t('collaboration.confirm_delete'))) {
                                                            router.delete(`${base}/entries/${entry.id}`, {
                                                                preserveScroll: true,
                                                            });
                                                        }
                                                    }}
                                                >
                                                    {t('collaboration.delete')}
                                                    <span className="sr-only"> {entry.concept}</span>
                                                </Button>
                                            </>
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
                                                {entry.approved
                                                    ? t('collaboration.unapprove')
                                                    : t('collaboration.approve')}
                                                <span className="sr-only"> {entry.concept}</span>
                                            </Button>
                                        ) : null}
                                    </div>
                                    {settings.allow_comments && entry.approved ? (
                                        <Comments
                                            action={`${base}/entries/${entry.id}/comments`}
                                            comments={entry.comments}
                                            label={entry.concept}
                                        />
                                    ) : null}
                                </dd>
                            </div>
                        ))}
                    </dl>
                )}

                {settings.can_add ? (
                    <Card>
                        <CardHeader>
                            <CardTitle className="text-base">{t('collaboration.glossary.add')}</CardTitle>
                            {settings.approval_required && !frame.manage ? (
                                <p className="text-xs text-muted-foreground">
                                    {t('collaboration.glossary.needs_approval')}
                                </p>
                            ) : null}
                        </CardHeader>
                        <CardContent>
                            <EntryForm action={`${base}/entries`} method="post" categories={categories} />
                        </CardContent>
                    </Card>
                ) : null}
            </div>
        </ActivityShell>
    );
}

function EntryForm({
    action,
    method,
    entry,
    categories,
    onDone,
}: {
    action: string;
    method: 'post' | 'put';
    entry?: Entry;
    categories: { id: number; name: string }[];
    onDone?: () => void;
}) {
    const t = useT();
    const id = entry ? `entry-${entry.id}` : 'new-entry';
    return (
        <Form
            action={action}
            method={method}
            className="grid gap-3"
            options={{ preserveScroll: true }}
            resetOnSuccess
            onSuccess={onDone}
        >
            {({ errors, processing }) => (
                <>
                    <Field label={t('collaboration.glossary.concept')} htmlFor={`${id}-concept`} error={errors.concept}>
                        <Input id={`${id}-concept`} name="concept" defaultValue={entry?.concept} required />
                    </Field>
                    <Field
                        label={t('collaboration.glossary.definition')}
                        htmlFor={`${id}-definition`}
                        error={errors.definition}
                        hint={t('collaboration.markdown_hint')}
                    >
                        <Textarea
                            id={`${id}-definition`}
                            name="definition"
                            rows={4}
                            defaultValue={entry?.definition}
                            required
                        />
                    </Field>
                    <Field
                        label={t('collaboration.glossary.aliases')}
                        htmlFor={`${id}-aliases`}
                        error={errors.aliases}
                        hint={t('collaboration.glossary.aliases_hint')}
                    >
                        <Input id={`${id}-aliases`} name="aliases" defaultValue={entry?.aliases.join(', ')} />
                    </Field>
                    {categories.length > 0 ? (
                        <fieldset className="grid gap-1">
                            <legend className="text-sm font-medium">{t('collaboration.glossary.categories')}</legend>
                            {categories.map((category) => (
                                <label key={category.id} className="flex items-center gap-2 text-sm">
                                    <input
                                        type="checkbox"
                                        name="category_ids[]"
                                        value={category.id}
                                        defaultChecked={entry?.category_ids.includes(category.id)}
                                    />
                                    {category.name}
                                </label>
                            ))}
                        </fieldset>
                    ) : null}
                    <div className="flex gap-2">
                        <Button type="submit" disabled={processing}>
                            {entry ? t('collaboration.save') : t('collaboration.glossary.add')}
                        </Button>
                        {onDone && entry ? (
                            <Button variant="ghost" onClick={onDone}>
                                {t('common.cancel')}
                            </Button>
                        ) : null}
                    </div>
                </>
            )}
        </Form>
    );
}
