import { Link, router } from '@inertiajs/react';
import { ArrowLeft } from 'lucide-react';

import type { ActivityRef, CourseRef } from '@/components/collaboration/shell';
import { Button } from '@/components/ui/button';
import { Table, Td, Th } from '@/components/ui/misc';
import { useT } from '@/i18n';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface Props {
    course: CourseRef;
    activity: ActivityRef;
    page: { id: number; title: string; version: number };
    versions: { version: number; author: string | null; note: string | null; created_at: string }[];
    from: number;
    to: number;
    diff: { kind: 'same' | 'added' | 'removed'; text: string }[] | null;
    editable: boolean;
    back: string;
    base: string;
}

export default function WikiHistory({ course, activity, page, versions, from, to, diff, editable, back, base }: Props) {
    const t = useT();

    return (
        <AppLayout title={`${t('collaboration.wiki.history_of', { title: page.title })} — ${course.title}`}>
            <div className="mb-4">
                <Link
                    href={back}
                    className="inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
                >
                    <ArrowLeft className="h-4 w-4" aria-hidden="true" /> {page.title}
                </Link>
            </div>
            <h1 className="mb-1 font-serif text-2xl font-semibold tracking-tight">
                {t('collaboration.wiki.history_of', { title: page.title })}
            </h1>
            <p className="mb-6 text-sm text-muted-foreground">{activity.title}</p>
            <div className="grid gap-6">
                <Table aria-label={t('collaboration.wiki.versions')}>
                    <thead>
                        <tr>
                            <Th>{t('collaboration.wiki.version')}</Th>
                            <Th>{t('collaboration.wiki.author')}</Th>
                            <Th>{t('collaboration.wiki.when')}</Th>
                            <Th>{t('collaboration.wiki.note')}</Th>
                            <Th>
                                <span className="sr-only">{t('collaboration.actions')}</span>
                            </Th>
                        </tr>
                    </thead>
                    <tbody>
                        {versions.map((version) => (
                            <tr key={version.version}>
                                <Td className="tabular-nums">
                                    {version.version}
                                    {version.version === page.version ? ` (${t('collaboration.wiki.current')})` : ''}
                                </Td>
                                <Td>{version.author ?? '—'}</Td>
                                <Td>{formatDateTime(version.created_at)}</Td>
                                <Td>{version.note ?? ''}</Td>
                                <Td className="flex flex-wrap gap-2">
                                    {version.version > 1 ? (
                                        <Link
                                            href={`${base}/history?from=${version.version - 1}&to=${version.version}`}
                                            className="text-sm text-primary underline-offset-4 hover:underline"
                                        >
                                            {t('collaboration.wiki.compare')}
                                            <span className="sr-only">
                                                {' '}
                                                {t('collaboration.wiki.version')} {version.version}
                                            </span>
                                        </Link>
                                    ) : null}
                                    {editable && version.version !== page.version ? (
                                        <Button
                                            size="sm"
                                            variant="outline"
                                            onClick={() => {
                                                if (
                                                    window.confirm(
                                                        t('collaboration.wiki.confirm_restore', {
                                                            version: version.version,
                                                        }),
                                                    )
                                                ) {
                                                    router.post(`${base}/restore`, { version: version.version });
                                                }
                                            }}
                                        >
                                            {t('collaboration.wiki.restore')}
                                            <span className="sr-only">
                                                {' '}
                                                {t('collaboration.wiki.version')} {version.version}
                                            </span>
                                        </Button>
                                    ) : null}
                                </Td>
                            </tr>
                        ))}
                    </tbody>
                </Table>

                {diff ? (
                    <section aria-labelledby="diff-title">
                        <h2 id="diff-title" className="mb-2 text-base font-semibold">
                            {t('collaboration.wiki.changes', { from, to })}
                        </h2>
                        <pre className="overflow-x-auto rounded-md border bg-card p-3 text-sm leading-6">
                            {diff.map((line, index) => (
                                <div
                                    key={index}
                                    className={
                                        line.kind === 'added'
                                            ? 'bg-emerald-50 text-emerald-900 dark:bg-emerald-950 dark:text-emerald-100'
                                            : line.kind === 'removed'
                                              ? 'bg-red-50 text-red-900 line-through dark:bg-red-950 dark:text-red-100'
                                              : ''
                                    }
                                >
                                    <span aria-hidden="true">
                                        {line.kind === 'added' ? '+ ' : line.kind === 'removed' ? '− ' : '  '}
                                    </span>
                                    <span className="sr-only">
                                        {line.kind === 'added'
                                            ? t('collaboration.wiki.added')
                                            : line.kind === 'removed'
                                              ? t('collaboration.wiki.removed')
                                              : ''}
                                    </span>
                                    {line.text || ' '}
                                </div>
                            ))}
                        </pre>
                    </section>
                ) : null}
            </div>
        </AppLayout>
    );
}
