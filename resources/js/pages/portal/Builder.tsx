import { Form, Link, router } from '@inertiajs/react';
import { Copy, ExternalLink, Eye, Monitor, Smartphone } from 'lucide-react';
import { useMemo, useState } from 'react';

import { BlockEditor } from '@/components/portal/block-editor';
import {
    blockLabels,
    type BlockType,
    type PortalBlock,
    type PortalLink,
    type PortalTheme,
} from '@/components/portal/types';
import { Badge } from '@/components/ui/badge';
import { Button, buttonClass } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input, Select, Textarea } from '@/components/ui/form';
import { PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { cn, formatDateTime } from '@/lib/utils';

interface Page {
    id: number;
    type: 'home' | 'catalog' | 'custom';
    slug: string;
    title: string;
    seo_title: string | null;
    seo_description: string | null;
    status: 'draft' | 'published';
    published_at: string | null;
    blocks: (PortalBlock & { published_config: unknown })[];
}

interface Props {
    organization: { id: number; name: string; slug: string };
    organizations: { id: number; name: string }[];
    portal: {
        id: number;
        status: 'draft' | 'published';
        published_at: string | null;
        updated_at: string;
        include_instructor_courses: boolean;
    };
    theme: PortalTheme;
    pages: Page[];
    selected_page_id: number | null;
    courses: { id: number }[];
    privacy: { allow_public_catalog: boolean };
    options: { fonts: string[]; button_styles: string[]; theme_modes: string[] };
}

const pageLabels = { home: 'Homepage', catalog: 'Catalogue', custom: 'Custom page' } as const;

function linksToText(links: PortalLink[]) {
    return (links ?? []).map((link) => `${link.label}|${link.href}`).join('\n');
}

function publicPath(org: string, page: Page) {
    if (page.type === 'home') return `/s/${org}`;
    if (page.type === 'catalog') return `/s/${org}/courses`;
    return `/s/${org}/p/${page.slug}`;
}

function ThemeCard({
    organization,
    portal,
    theme,
    options,
}: Pick<Props, 'organization' | 'portal' | 'theme' | 'options'>) {
    return (
        <Card>
            <CardHeader>
                <CardTitle>Branding</CardTitle>
                <CardDescription>Theme changes are saved as a draft until you publish.</CardDescription>
            </CardHeader>
            <CardContent>
                <Form
                    action={`/dashboard/organizations/${organization.id}/portal/theme`}
                    method="put"
                    options={{ preserveScroll: true }}
                    className="grid gap-4"
                >
                    {({ errors, processing }) => (
                        <>
                            <div className="flex items-center gap-4">
                                {theme.logo_url ? (
                                    <img
                                        src={theme.logo_url}
                                        alt="Current logo"
                                        className="h-12 w-auto rounded border bg-white p-1"
                                    />
                                ) : null}
                                <Field
                                    label="Logo"
                                    htmlFor="logo"
                                    error={errors.logo}
                                    className="flex-1"
                                    hint="PNG, JPEG or WebP up to 2 MB."
                                >
                                    <Input id="logo" name="logo" type="file" accept="image/*" className="py-1.5" />
                                </Field>
                            </div>
                            {theme.logo_url ? (
                                <Checkbox name="remove_logo" value="1" label="Remove current logo" />
                            ) : null}
                            <div className="grid grid-cols-2 gap-4">
                                <Field label="Primary colour" htmlFor="primary_color" error={errors.primary_color}>
                                    <Input
                                        id="primary_color"
                                        name="primary_color"
                                        type="color"
                                        defaultValue={theme.primary_color}
                                        className="h-10 p-1"
                                    />
                                </Field>
                                <Field label="Accent colour" htmlFor="accent_color" error={errors.accent_color}>
                                    <Input
                                        id="accent_color"
                                        name="accent_color"
                                        type="color"
                                        defaultValue={theme.accent_color}
                                        className="h-10 p-1"
                                    />
                                </Field>
                            </div>
                            <div className="grid grid-cols-3 gap-3">
                                <Field label="Font" htmlFor="font_family" error={errors.font_family}>
                                    <Select id="font_family" name="font_family" defaultValue={theme.font_family}>
                                        {options.fonts.map((font) => (
                                            <option key={font} value={font} className="capitalize">
                                                {font}
                                            </option>
                                        ))}
                                    </Select>
                                </Field>
                                <Field label="Buttons" htmlFor="button_style" error={errors.button_style}>
                                    <Select id="button_style" name="button_style" defaultValue={theme.button_style}>
                                        {options.button_styles.map((style) => (
                                            <option key={style} value={style}>
                                                {style}
                                            </option>
                                        ))}
                                    </Select>
                                </Field>
                                <Field label="Theme" htmlFor="theme_mode" error={errors.theme_mode}>
                                    <Select id="theme_mode" name="theme_mode" defaultValue={theme.theme_mode}>
                                        {options.theme_modes.map((mode) => (
                                            <option key={mode} value={mode}>
                                                {mode}
                                            </option>
                                        ))}
                                    </Select>
                                </Field>
                            </div>
                            <Field
                                label="Navigation links"
                                htmlFor="nav_links"
                                error={errors.nav_links}
                                hint="One per line: Label|courses or Label|https://example.com"
                            >
                                <Textarea
                                    id="nav_links"
                                    name="nav_links"
                                    defaultValue={linksToText(theme.nav_links)}
                                    className="min-h-20 font-mono text-xs"
                                />
                            </Field>
                            <Field label="Footer links" htmlFor="footer_links" error={errors.footer_links}>
                                <Textarea
                                    id="footer_links"
                                    name="footer_links"
                                    defaultValue={linksToText(theme.footer_links)}
                                    className="min-h-16 font-mono text-xs"
                                />
                            </Field>
                            <Checkbox
                                name="include_instructor_courses"
                                value="1"
                                defaultChecked={portal.include_instructor_courses}
                                label="Also list public courses our instructors teach outside the organisation"
                            />
                            <div>
                                <Button type="submit" size="sm" disabled={processing}>
                                    Save branding
                                </Button>
                            </div>
                        </>
                    )}
                </Form>
            </CardContent>
        </Card>
    );
}

function EmbedCard({ organization, catalogPublic }: { organization: Props['organization']; catalogPublic: boolean }) {
    const [limit, setLimit] = useState(6);
    const [layout, setLayout] = useState<'grid' | 'list'>('grid');
    const origin = typeof window === 'undefined' ? '' : window.location.origin;
    const snippet = `<iframe src="${origin}/embed/${organization.slug}/courses?limit=${limit}&layout=${layout}" title="${organization.name} courses" width="100%" height="${layout === 'grid' ? 640 : 520}" style="border:0" loading="lazy"></iframe>`;

    return (
        <Card>
            <CardHeader>
                <CardTitle>Embeddable course widget</CardTitle>
                <CardDescription>Paste this snippet into any website to list your published courses.</CardDescription>
            </CardHeader>
            <CardContent className="grid gap-3">
                {!catalogPublic ? (
                    <p
                        role="alert"
                        className="rounded-md bg-amber-50 p-3 text-sm text-amber-900 dark:bg-amber-950 dark:text-amber-100"
                    >
                        The public catalogue is switched off in privacy settings, so the widget will not load.
                    </p>
                ) : null}
                <div className="grid grid-cols-2 gap-3">
                    <Field label="Courses" htmlFor="embed-limit">
                        <Input
                            id="embed-limit"
                            type="number"
                            min={1}
                            max={24}
                            value={limit}
                            onChange={(event) => setLimit(Math.max(1, Math.min(24, Number(event.target.value) || 1)))}
                        />
                    </Field>
                    <Field label="Layout" htmlFor="embed-layout">
                        <Select
                            id="embed-layout"
                            value={layout}
                            onChange={(event) => setLayout(event.target.value as 'grid' | 'list')}
                        >
                            <option value="grid">Grid</option>
                            <option value="list">List</option>
                        </Select>
                    </Field>
                </div>
                <Textarea
                    readOnly
                    value={snippet}
                    aria-label="Embed snippet"
                    className="min-h-24 font-mono text-xs"
                    onFocus={(event) => event.currentTarget.select()}
                />
                <div className="flex gap-2">
                    <Button size="sm" variant="outline" onClick={() => void navigator.clipboard?.writeText(snippet)}>
                        <Copy className="h-4 w-4" aria-hidden="true" /> Copy snippet
                    </Button>
                    <a
                        href={`/embed/${organization.slug}/courses?limit=${limit}&layout=${layout}`}
                        target="_blank"
                        rel="noopener"
                        className={buttonClass('ghost', 'sm')}
                    >
                        <ExternalLink className="h-4 w-4" aria-hidden="true" /> Open widget
                    </a>
                </div>
            </CardContent>
        </Card>
    );
}

export default function Builder({
    organization,
    organizations,
    portal,
    theme,
    pages,
    selected_page_id,
    privacy,
    options,
}: Props) {
    const page = useMemo(
        () => pages.find((item) => item.id === selected_page_id) ?? pages[0],
        [pages, selected_page_id],
    );
    const [device, setDevice] = useState<'desktop' | 'mobile'>('desktop');
    const [newBlock, setNewBlock] = useState<BlockType>('rich_text');
    const [previewKey, setPreviewKey] = useState(0);
    const published = portal.status === 'published';
    const hasDraftChanges =
        !published ||
        new Date(portal.updated_at) > new Date(portal.published_at ?? 0) ||
        pages.some((p) => p.blocks.some((b) => JSON.stringify(b.config) !== JSON.stringify(b.published_config)));

    return (
        <AppLayout title={`Portal · ${organization.name}`} wide>
            <PageHeader
                eyebrow={organization.name}
                title="Portal builder"
                description="Design your branded learning site. Edits stay in draft until you publish."
                actions={
                    <>
                        {organizations.length > 1 ? (
                            <Select
                                aria-label="Organisation"
                                value={organization.id}
                                onChange={(event) =>
                                    router.get('/dashboard/site', { organization: event.target.value })
                                }
                                className="h-9 w-56"
                            >
                                {organizations.map((org) => (
                                    <option key={org.id} value={org.id}>
                                        {org.name}
                                    </option>
                                ))}
                            </Select>
                        ) : null}
                        <Badge variant={published ? 'success' : 'warning'} className="self-center">
                            {published ? `Live · published ${formatDateTime(portal.published_at)}` : 'Not published'}
                        </Badge>
                        {hasDraftChanges && published ? (
                            <Badge variant="gold" className="self-center">
                                Unpublished changes
                            </Badge>
                        ) : null}
                        {published ? (
                            <a
                                href={`/s/${organization.slug}`}
                                target="_blank"
                                rel="noopener"
                                className={buttonClass('outline', 'sm')}
                            >
                                <ExternalLink className="h-4 w-4" aria-hidden="true" /> View live site
                            </a>
                        ) : null}
                        <Button
                            size="sm"
                            variant="gold"
                            onClick={() =>
                                router.post(
                                    `/dashboard/organizations/${organization.id}/portal/publication`,
                                    {},
                                    { preserveScroll: true },
                                )
                            }
                        >
                            Publish changes
                        </Button>
                        {published ? (
                            <Button
                                size="sm"
                                variant="ghost"
                                onClick={() => {
                                    if (confirm('Take the public portal offline?'))
                                        router.delete(
                                            `/dashboard/organizations/${organization.id}/portal/publication`,
                                            { preserveScroll: true },
                                        );
                                }}
                            >
                                Unpublish
                            </Button>
                        ) : null}
                    </>
                }
            />

            <div className="grid gap-6 xl:grid-cols-[26rem_1fr]">
                <div className="grid content-start gap-6">
                    <Card>
                        <CardHeader>
                            <CardTitle>Pages</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-3">
                            <ul className="grid gap-1">
                                {pages.map((item) => (
                                    <li key={item.id}>
                                        <Link
                                            href={`/dashboard/site?organization=${organization.id}&page=${item.id}`}
                                            preserveScroll
                                            aria-current={item.id === page?.id ? 'page' : undefined}
                                            className={cn(
                                                'flex items-center justify-between rounded-md px-3 py-2 text-sm hover:bg-muted',
                                                item.id === page?.id && 'bg-muted font-medium',
                                            )}
                                        >
                                            <span>{item.title}</span>
                                            <span className="text-xs text-muted-foreground">
                                                {pageLabels[item.type]}
                                            </span>
                                        </Link>
                                    </li>
                                ))}
                            </ul>
                            <Form
                                action={`/dashboard/organizations/${organization.id}/portal/pages`}
                                method="post"
                                resetOnSuccess
                                className="grid gap-2 border-t pt-3"
                            >
                                {({ errors, processing }) => (
                                    <>
                                        <div className="grid grid-cols-2 gap-2">
                                            <Field label="New page title" htmlFor="page-title" error={errors.title}>
                                                <Input id="page-title" name="title" required />
                                            </Field>
                                            <Field label="Address" htmlFor="page-slug" error={errors.slug}>
                                                <Input
                                                    id="page-slug"
                                                    name="slug"
                                                    required
                                                    placeholder="about"
                                                    pattern="[a-z0-9_-]+"
                                                />
                                            </Field>
                                        </div>
                                        <Button
                                            type="submit"
                                            size="sm"
                                            variant="outline"
                                            disabled={processing}
                                            className="justify-self-start"
                                        >
                                            Add custom page
                                        </Button>
                                    </>
                                )}
                            </Form>
                        </CardContent>
                    </Card>

                    {page ? (
                        <Card>
                            <CardHeader>
                                <CardTitle>{page.title}</CardTitle>
                                <CardDescription>
                                    Public address: <code>{publicPath(organization.slug, page)}</code>
                                </CardDescription>
                            </CardHeader>
                            <CardContent className="grid gap-4">
                                <Form
                                    key={page.id}
                                    action={`/dashboard/site/pages/${page.id}`}
                                    method="put"
                                    options={{ preserveScroll: true }}
                                    className="grid gap-3"
                                >
                                    {({ errors, processing }) => (
                                        <>
                                            <Field label="Page title" htmlFor="title" error={errors.title}>
                                                <Input id="title" name="title" defaultValue={page.title} required />
                                            </Field>
                                            <Field label="SEO title" htmlFor="seo_title" error={errors.seo_title}>
                                                <Input
                                                    id="seo_title"
                                                    name="seo_title"
                                                    defaultValue={page.seo_title ?? ''}
                                                />
                                            </Field>
                                            <Field
                                                label="SEO description"
                                                htmlFor="seo_description"
                                                error={errors.seo_description}
                                            >
                                                <Textarea
                                                    id="seo_description"
                                                    name="seo_description"
                                                    defaultValue={page.seo_description ?? ''}
                                                    className="min-h-16"
                                                />
                                            </Field>
                                            <div className="flex gap-2">
                                                <Button type="submit" size="sm" disabled={processing}>
                                                    Save page
                                                </Button>
                                                {page.type === 'custom' ? (
                                                    <Button
                                                        size="sm"
                                                        variant="ghost"
                                                        onClick={() => {
                                                            if (confirm('Delete this page?'))
                                                                router.delete(`/dashboard/site/pages/${page.id}`);
                                                        }}
                                                    >
                                                        Delete page
                                                    </Button>
                                                ) : null}
                                            </div>
                                        </>
                                    )}
                                </Form>

                                <div className="grid gap-2 border-t pt-4">
                                    <h3 className="text-sm font-semibold">Blocks</h3>
                                    {page.blocks.length === 0 ? (
                                        <p className="text-sm text-muted-foreground">No blocks yet.</p>
                                    ) : null}
                                    {page.blocks.map((block, index) => (
                                        <BlockEditor
                                            key={`${block.id}-${JSON.stringify(block.config)}`}
                                            block={block}
                                            isFirst={index === 0}
                                            isLast={index === page.blocks.length - 1}
                                        />
                                    ))}
                                    <div className="flex items-end gap-2 pt-2">
                                        <Field label="Add a block" htmlFor="new-block" className="flex-1">
                                            <Select
                                                id="new-block"
                                                value={newBlock}
                                                onChange={(event) => setNewBlock(event.target.value as BlockType)}
                                            >
                                                {(Object.keys(blockLabels) as BlockType[]).map((type) => (
                                                    <option key={type} value={type}>
                                                        {blockLabels[type]}
                                                    </option>
                                                ))}
                                            </Select>
                                        </Field>
                                        <Button
                                            size="sm"
                                            variant="outline"
                                            onClick={() =>
                                                router.post(
                                                    `/dashboard/site/pages/${page.id}/blocks`,
                                                    { kind: newBlock },
                                                    { preserveScroll: true },
                                                )
                                            }
                                        >
                                            Add
                                        </Button>
                                    </div>
                                </div>
                            </CardContent>
                        </Card>
                    ) : null}

                    <ThemeCard organization={organization} portal={portal} theme={theme} options={options} />
                    <EmbedCard organization={organization} catalogPublic={privacy.allow_public_catalog} />
                </div>

                {page ? (
                    <Card className="flex min-h-[40rem] flex-col overflow-hidden xl:sticky xl:top-6 xl:h-[calc(100vh-3rem)]">
                        <div className="flex items-center justify-between gap-2 border-b px-4 py-2">
                            <span className="flex items-center gap-2 text-sm font-medium">
                                <Eye className="h-4 w-4" aria-hidden="true" /> Draft preview
                            </span>
                            <div className="flex gap-1" role="group" aria-label="Preview size">
                                <Button
                                    size="sm"
                                    variant={device === 'desktop' ? 'default' : 'ghost'}
                                    aria-pressed={device === 'desktop'}
                                    onClick={() => setDevice('desktop')}
                                >
                                    <Monitor className="h-4 w-4" aria-hidden="true" /> Desktop
                                </Button>
                                <Button
                                    size="sm"
                                    variant={device === 'mobile' ? 'default' : 'ghost'}
                                    aria-pressed={device === 'mobile'}
                                    onClick={() => setDevice('mobile')}
                                >
                                    <Smartphone className="h-4 w-4" aria-hidden="true" /> Mobile
                                </Button>
                                <Button size="sm" variant="ghost" onClick={() => setPreviewKey((key) => key + 1)}>
                                    Refresh
                                </Button>
                            </div>
                        </div>
                        <div className="flex flex-1 justify-center overflow-auto bg-muted p-4">
                            <iframe
                                key={`${page.id}-${previewKey}-${portal.updated_at}`}
                                src={`/dashboard/site/pages/${page.id}/preview`}
                                title={`Draft preview of ${page.title}`}
                                className={cn(
                                    'h-full rounded-md border bg-white shadow-sm',
                                    device === 'mobile' ? 'w-[390px]' : 'w-full',
                                )}
                            />
                        </div>
                    </Card>
                ) : null}
            </div>
        </AppLayout>
    );
}
