import { Link } from '@inertiajs/react';
import { History, Pencil } from 'lucide-react';

import { ActivityShell, type ActivityRef, type CourseRef, type Frame } from '@/components/collaboration/shell';
import { LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { useT } from '@/i18n';
import { formatDateTime } from '@/lib/utils';

interface Props {
    course: CourseRef;
    activity: ActivityRef;
    page: {
        id: number;
        title: string;
        html: string;
        version: number;
        updated_at: string;
        updated_by: string | null;
    } | null;
    title: string;
    pages: { id: number; title: string }[];
    base: string;
    edit_url: string;
    history_url: string | null;
    editable: boolean;
    subwikis: { label: string; url: string; current: boolean }[];
    frame: Frame;
}

export default function Wiki({
    course,
    activity,
    page,
    title,
    pages,
    base,
    edit_url,
    history_url,
    editable,
    subwikis,
    frame,
}: Props) {
    const t = useT();
    const query = (name: string) => `?page=${encodeURIComponent(name)}`;

    return (
        <ActivityShell course={course} activity={activity} frame={frame}>
            {subwikis.length > 0 ? (
                <nav aria-label={t('collaboration.wiki.switch')} className="mb-4 flex flex-wrap gap-1">
                    {subwikis.map((subwiki) => (
                        <Link
                            key={subwiki.url}
                            href={subwiki.url}
                            aria-current={subwiki.current ? 'page' : undefined}
                            className="rounded-full border px-3 py-1 text-xs hover:bg-muted aria-[current=page]:border-gold aria-[current=page]:bg-accent"
                        >
                            {subwiki.label}
                        </Link>
                    ))}
                </nav>
            ) : null}
            <div className="grid gap-6 md:grid-cols-[1fr_200px]">
                <Card>
                    <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2">
                        <CardTitle className="text-xl">{page?.title ?? title}</CardTitle>
                        <div className="flex gap-2">
                            {editable ? (
                                <LinkButton href={`${edit_url}${query(page?.title ?? title)}`} size="sm">
                                    <Pencil className="h-4 w-4" aria-hidden="true" />
                                    {page ? t('collaboration.wiki.edit_page') : t('collaboration.wiki.create_page')}
                                </LinkButton>
                            ) : null}
                            {history_url ? (
                                <LinkButton href={history_url} size="sm" variant="outline">
                                    <History className="h-4 w-4" aria-hidden="true" /> {t('collaboration.wiki.history')}
                                </LinkButton>
                            ) : null}
                        </div>
                    </CardHeader>
                    <CardContent>
                        {page && page.version > 0 ? (
                            <>
                                <div
                                    className="prose-lesson max-w-none"
                                    dangerouslySetInnerHTML={{ __html: page.html }}
                                />
                                <p className="mt-6 text-xs text-muted-foreground">
                                    {t('collaboration.wiki.last_edit', {
                                        version: page.version,
                                        name: page.updated_by ?? '—',
                                        date: formatDateTime(page.updated_at),
                                    })}
                                </p>
                            </>
                        ) : (
                            <p className="text-sm text-muted-foreground">{t('collaboration.wiki.empty_page')}</p>
                        )}
                    </CardContent>
                </Card>
                <nav aria-label={t('collaboration.wiki.pages')}>
                    <h2 className="mb-2 text-sm font-semibold">{t('collaboration.wiki.pages')}</h2>
                    <ul className="grid gap-1 text-sm">
                        {pages.map((item) => (
                            <li key={item.id}>
                                <Link
                                    href={`${base}${query(item.title)}`}
                                    aria-current={item.title === page?.title ? 'page' : undefined}
                                    className="text-primary underline-offset-4 hover:underline aria-[current=page]:font-semibold"
                                >
                                    {item.title}
                                </Link>
                            </li>
                        ))}
                    </ul>
                </nav>
            </div>
        </ActivityShell>
    );
}
