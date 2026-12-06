import { Form } from '@inertiajs/react';
import { ArrowLeft, ExternalLink, Search, X } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';

import { Button, LinkButton } from '@/components/ui/button';
import { Field, Input, InputError, Textarea } from '@/components/ui/form';

import { ActivityIcon } from './activity-icon';

export interface ChooserEntry {
    kind: string;
    label: string;
    description: string;
    icon: string;
    signals: string[];
    creation: { type: 'inline' | 'screen' };
    create_url: string | null;
}

/** Moodle's activity chooser, but searchable and keyboard friendly. */
export function ActivityChooser({
    open,
    onClose,
    entries,
    base,
    section,
}: {
    open: boolean;
    onClose: () => void;
    entries: ChooserEntry[];
    base: string;
    section: { id: number; title: string };
}) {
    const [query, setQuery] = useState('');
    const [chosen, setChosen] = useState<ChooserEntry | null>(null);
    const search = useRef<HTMLInputElement>(null);

    useEffect(() => {
        if (!open) return;
        setQuery('');
        setChosen(null);
        const timer = window.setTimeout(() => search.current?.focus(), 0);
        const onKey = (event: KeyboardEvent) => {
            if (event.key === 'Escape') onClose();
        };
        window.addEventListener('keydown', onKey);
        return () => {
            window.clearTimeout(timer);
            window.removeEventListener('keydown', onKey);
        };
    }, [open, onClose]);

    const matches = useMemo(() => {
        const needle = query.trim().toLowerCase();
        if (!needle) return entries;
        return entries.filter((entry) =>
            `${entry.label} ${entry.description} ${entry.kind}`.toLowerCase().includes(needle),
        );
    }, [entries, query]);

    if (!open) return null;

    return (
        <div className="fixed inset-0 z-50 flex items-start justify-center bg-navy/40 p-4 sm:items-center">
            <div
                role="dialog"
                aria-modal="true"
                aria-labelledby="activity-chooser-title"
                className="flex max-h-[85vh] w-full max-w-2xl flex-col overflow-hidden rounded-lg border bg-card shadow-xl"
            >
                <div className="flex items-center justify-between gap-3 border-b px-5 py-4">
                    <div>
                        <h2 id="activity-chooser-title" className="text-base font-semibold">
                            {chosen ? `Add ${chosen.label.toLowerCase()}` : 'Add an activity'}
                        </h2>
                        <p className="text-xs text-muted-foreground">to {section.title}</p>
                    </div>
                    <Button size="icon" variant="ghost" className="h-8 w-8" aria-label="Close" onClick={onClose}>
                        <X className="h-4 w-4" />
                    </Button>
                </div>

                {chosen ? (
                    <ChosenForm
                        entry={chosen}
                        base={base}
                        section={section}
                        onBack={() => setChosen(null)}
                        onDone={onClose}
                    />
                ) : (
                    <>
                        <div className="border-b px-5 py-3">
                            <label className="relative block">
                                <span className="sr-only">Search activities</span>
                                <Search
                                    className="absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-muted-foreground"
                                    aria-hidden="true"
                                />
                                <Input
                                    ref={search}
                                    value={query}
                                    onChange={(event) => setQuery(event.target.value)}
                                    placeholder="Search activities"
                                    className="pl-9"
                                    aria-label="Search activities"
                                />
                            </label>
                        </div>
                        <ul className="grid gap-2 overflow-y-auto p-4 sm:grid-cols-2" aria-label="Activity types">
                            {matches.map((entry) => (
                                <li key={entry.kind}>
                                    <button
                                        type="button"
                                        onClick={() => setChosen(entry)}
                                        className="flex h-full w-full items-start gap-3 rounded-md border bg-background p-3 text-left hover:border-gold hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
                                    >
                                        <span className="mt-0.5 rounded-md bg-primary/10 p-2 text-primary">
                                            <ActivityIcon name={entry.icon} className="h-4 w-4" />
                                        </span>
                                        <span className="min-w-0">
                                            <span className="block text-sm font-medium">{entry.label}</span>
                                            <span className="block text-xs text-muted-foreground">
                                                {entry.description}
                                            </span>
                                        </span>
                                    </button>
                                </li>
                            ))}
                            {matches.length === 0 ? (
                                <li className="col-span-full py-6 text-center text-sm text-muted-foreground">
                                    No activity types match “{query}”.
                                </li>
                            ) : null}
                        </ul>
                    </>
                )}
            </div>
        </div>
    );
}

function ChosenForm({
    entry,
    base,
    section,
    onBack,
    onDone,
}: {
    entry: ChooserEntry;
    base: string;
    section: { id: number; title: string };
    onBack: () => void;
    onDone: () => void;
}) {
    if (entry.creation.type === 'screen') {
        return (
            <div className="grid gap-4 p-5">
                <p className="text-sm text-muted-foreground">{entry.description}</p>
                <p className="text-sm">
                    {entry.label}s have their own editor. Create it there and it appears in this outline automatically;
                    you can then move it into {section.title}.
                </p>
                <div className="flex gap-2">
                    <Button variant="ghost" onClick={onBack}>
                        <ArrowLeft className="h-4 w-4" aria-hidden="true" /> Back
                    </Button>
                    {entry.create_url ? (
                        <LinkButton href={entry.create_url}>
                            Open {entry.label.toLowerCase()} editor{' '}
                            <ExternalLink className="h-4 w-4" aria-hidden="true" />
                        </LinkButton>
                    ) : null}
                </div>
            </div>
        );
    }

    return (
        <Form
            action={`${base}/activities`}
            method="post"
            className="grid gap-4 p-5"
            options={{ preserveScroll: true }}
            onSuccess={onDone}
        >
            {({ errors, processing }) => (
                <>
                    <input type="hidden" name="section_id" value={section.id} />
                    <input type="hidden" name="kind" value={entry.kind} />
                    <Field label="Title" htmlFor="activity-title" error={errors.title}>
                        <Input id="activity-title" name="title" required autoFocus />
                    </Field>
                    {entry.kind === 'url' ? (
                        <Field label="Web address" htmlFor="activity-url" error={errors.url}>
                            <Input id="activity-url" name="url" type="url" placeholder="https://" required />
                        </Field>
                    ) : null}
                    {entry.kind === 'page' ? (
                        <Field
                            label="Page content (Markdown)"
                            htmlFor="activity-body"
                            error={errors.body}
                            hint="You can keep editing it after it's added."
                        >
                            <Textarea id="activity-body" name="body" rows={6} />
                        </Field>
                    ) : null}
                    <InputError message={errors.kind ?? errors.section_id} />
                    <div className="flex gap-2">
                        <Button variant="ghost" onClick={onBack}>
                            <ArrowLeft className="h-4 w-4" aria-hidden="true" /> Back
                        </Button>
                        <Button type="submit" disabled={processing}>
                            Add {entry.label.toLowerCase()}
                        </Button>
                    </div>
                </>
            )}
        </Form>
    );
}
