import { Form, router } from '@inertiajs/react';
import { ArrowDown, ArrowUp, Plus, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { Button } from '@/components/ui/button';
import { Field, Input, InputError, Select, Textarea } from '@/components/ui/form';

import { blockLabels, type BlockConfig, type PortalBlock } from './types';

const fieldsByType: Record<string, (keyof BlockConfig)[]> = {
    hero: ['eyebrow', 'heading', 'body', 'cta_label', 'cta_href'],
    featured_courses: ['eyebrow', 'heading', 'body', 'course_limit'],
    course_catalog: ['heading', 'body', 'course_limit'],
    rich_text: ['heading', 'body'],
    image: ['image_url', 'image_alt', 'caption'],
    image_text: ['eyebrow', 'heading', 'body', 'image_url', 'image_alt', 'image_side', 'cta_label', 'cta_href'],
    faq: ['heading', 'body'],
    testimonials: ['heading', 'body'],
    cta: ['heading', 'body', 'cta_label', 'cta_href'],
    login_signup: ['heading', 'body'],
};

const itemFields: Record<string, [string, string]> = {
    faq: ['question', 'answer'],
    testimonials: ['quote', 'author'],
};

const labels: Partial<Record<keyof BlockConfig, string>> = {
    eyebrow: 'Eyebrow',
    heading: 'Heading',
    body: 'Body',
    cta_label: 'Button label',
    cta_href: 'Button link',
    course_limit: 'Number of courses',
    image_url: 'Image URL',
    image_alt: 'Image alt text',
    image_side: 'Image side',
    caption: 'Caption',
};

export function BlockEditor({ block, isFirst, isLast }: { block: PortalBlock; isFirst: boolean; isLast: boolean }) {
    const [config, setConfig] = useState<BlockConfig>(block.config ?? {});
    const [mode, setMode] = useState<'form' | 'json'>('form');
    const [json, setJson] = useState(() => JSON.stringify(block.config ?? {}, null, 2));
    const fields = fieldsByType[block.type] ?? [];
    const pair = itemFields[block.type];
    const id = (key: string) => `block-${block.id}-${key}`;

    function set<K extends keyof BlockConfig>(key: K, value: BlockConfig[K]) {
        setConfig((current) => {
            const next = { ...current, [key]: value };
            setJson(JSON.stringify(next, null, 2));
            return next;
        });
    }

    function setItems(items: Record<string, string>[]) {
        set('items', items);
    }

    const payload = mode === 'json' ? json : JSON.stringify(config);
    const move = (direction: 'up' | 'down') =>
        router.put(`/dashboard/site/blocks/${block.id}/position`, { direction }, { preserveScroll: true });

    return (
        <details className="group rounded-lg border bg-card">
            <summary className="flex cursor-pointer items-center justify-between gap-3 px-4 py-3">
                <span className="font-medium">
                    {blockLabels[block.type]}
                    {config.heading ? (
                        <span className="ml-2 text-sm font-normal text-muted-foreground">— {config.heading}</span>
                    ) : null}
                </span>
                <span className="flex items-center gap-1" onClick={(event) => event.preventDefault()}>
                    <Button
                        size="icon"
                        variant="ghost"
                        className="h-8 w-8"
                        disabled={isFirst}
                        onClick={() => move('up')}
                        aria-label={`Move ${blockLabels[block.type]} up`}
                    >
                        <ArrowUp className="h-4 w-4" />
                    </Button>
                    <Button
                        size="icon"
                        variant="ghost"
                        className="h-8 w-8"
                        disabled={isLast}
                        onClick={() => move('down')}
                        aria-label={`Move ${blockLabels[block.type]} down`}
                    >
                        <ArrowDown className="h-4 w-4" />
                    </Button>
                    <Button
                        size="icon"
                        variant="ghost"
                        className="h-8 w-8"
                        aria-label={`Remove ${blockLabels[block.type]}`}
                        onClick={() => {
                            if (confirm('Remove this block from the draft?'))
                                router.delete(`/dashboard/site/blocks/${block.id}`, { preserveScroll: true });
                        }}
                    >
                        <Trash2 className="h-4 w-4" />
                    </Button>
                </span>
            </summary>
            <div className="border-t p-4">
                <div className="mb-4 flex gap-2 text-sm" role="tablist" aria-label="Editor mode">
                    <Button
                        size="sm"
                        variant={mode === 'form' ? 'default' : 'outline'}
                        role="tab"
                        aria-selected={mode === 'form'}
                        onClick={() => setMode('form')}
                    >
                        Form
                    </Button>
                    <Button
                        size="sm"
                        variant={mode === 'json' ? 'default' : 'outline'}
                        role="tab"
                        aria-selected={mode === 'json'}
                        onClick={() => {
                            setJson(JSON.stringify(config, null, 2));
                            setMode('json');
                        }}
                    >
                        JSON
                    </Button>
                </div>
                <Form
                    action={`/dashboard/site/blocks/${block.id}`}
                    method="put"
                    options={{ preserveScroll: true }}
                    className="grid gap-3"
                >
                    {({ errors, processing }) => (
                        <>
                            <input type="hidden" name="config" value={payload} />
                            {mode === 'json' ? (
                                <Field
                                    label="Block JSON"
                                    htmlFor={id('json')}
                                    hint="Unknown keys are ignored. Links must be relative or http(s)."
                                >
                                    <Textarea
                                        id={id('json')}
                                        value={json}
                                        onChange={(event) => setJson(event.target.value)}
                                        className="min-h-64 font-mono text-xs"
                                        spellCheck={false}
                                    />
                                </Field>
                            ) : (
                                <>
                                    {fields.map((key) =>
                                        key === 'body' ? (
                                            <Field key={key} label={labels[key]} htmlFor={id(key)}>
                                                <Textarea
                                                    id={id(key)}
                                                    value={(config[key] as string) ?? ''}
                                                    onChange={(event) => set(key, event.target.value)}
                                                />
                                            </Field>
                                        ) : key === 'course_limit' ? (
                                            <Field key={key} label={labels[key]} htmlFor={id(key)}>
                                                <Input
                                                    id={id(key)}
                                                    type="number"
                                                    min={1}
                                                    max={24}
                                                    value={config.course_limit ?? 3}
                                                    onChange={(event) =>
                                                        set('course_limit', Number(event.target.value))
                                                    }
                                                    className="w-28"
                                                />
                                            </Field>
                                        ) : key === 'image_side' ? (
                                            <Field key={key} label={labels[key]} htmlFor={id(key)}>
                                                <Select
                                                    id={id(key)}
                                                    value={config.image_side ?? 'right'}
                                                    onChange={(event) =>
                                                        set('image_side', event.target.value as 'left' | 'right')
                                                    }
                                                    className="w-32"
                                                >
                                                    <option value="left">Left</option>
                                                    <option value="right">Right</option>
                                                </Select>
                                            </Field>
                                        ) : (
                                            <Field
                                                key={key}
                                                label={labels[key]}
                                                htmlFor={id(key)}
                                                hint={
                                                    key === 'cta_href'
                                                        ? 'Use "courses" or "p/about" for portal pages, /register, or a full https:// URL.'
                                                        : undefined
                                                }
                                            >
                                                <Input
                                                    id={id(key)}
                                                    value={(config[key] as string) ?? ''}
                                                    onChange={(event) => set(key, event.target.value)}
                                                />
                                            </Field>
                                        ),
                                    )}
                                    {block.type === 'image' || block.type === 'image_text' ? (
                                        <Field
                                            label="Or upload an image"
                                            htmlFor={id('image')}
                                            hint="PNG, JPEG, GIF or WebP up to 4 MB."
                                        >
                                            <Input
                                                id={id('image')}
                                                name="image"
                                                type="file"
                                                accept="image/*"
                                                className="py-1.5"
                                            />
                                        </Field>
                                    ) : null}
                                    {pair ? (
                                        <fieldset className="grid gap-3">
                                            <legend className="mb-1 text-sm font-medium">Items</legend>
                                            {(config.items ?? []).map((item, index) => (
                                                <div key={index} className="grid gap-2 rounded-md border p-3">
                                                    {pair.map((field) => (
                                                        <Field
                                                            key={field}
                                                            label={`${field[0].toUpperCase()}${field.slice(1)} ${index + 1}`}
                                                            htmlFor={id(`${field}-${index}`)}
                                                        >
                                                            <Input
                                                                id={id(`${field}-${index}`)}
                                                                value={item[field] ?? ''}
                                                                onChange={(event) => {
                                                                    const items = [...(config.items ?? [])];
                                                                    items[index] = {
                                                                        ...items[index],
                                                                        [field]: event.target.value,
                                                                    };
                                                                    setItems(items);
                                                                }}
                                                            />
                                                        </Field>
                                                    ))}
                                                    <Button
                                                        size="sm"
                                                        variant="ghost"
                                                        className="justify-self-start"
                                                        onClick={() =>
                                                            setItems((config.items ?? []).filter((_, i) => i !== index))
                                                        }
                                                    >
                                                        Remove item
                                                    </Button>
                                                </div>
                                            ))}
                                            <Button
                                                size="sm"
                                                variant="outline"
                                                className="justify-self-start"
                                                onClick={() =>
                                                    setItems([
                                                        ...(config.items ?? []),
                                                        { [pair[0]]: '', [pair[1]]: '' },
                                                    ])
                                                }
                                            >
                                                <Plus className="h-4 w-4" aria-hidden="true" /> Add item
                                            </Button>
                                        </fieldset>
                                    ) : null}
                                </>
                            )}
                            <InputError message={errors.config ?? errors.image} />
                            <div>
                                <Button type="submit" size="sm" disabled={processing}>
                                    Save draft
                                </Button>
                            </div>
                        </>
                    )}
                </Form>
            </div>
        </details>
    );
}
