import { Form, Link, router } from '@inertiajs/react';
import { ArrowLeft, Lock } from 'lucide-react';

import type { ActivityRef, CourseRef } from '@/components/collaboration/shell';
import { Button } from '@/components/ui/button';
import { Field, Input, Textarea } from '@/components/ui/form';
import { useT } from '@/i18n';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface Props {
    course: CourseRef;
    activity: ActivityRef;
    page: { id: number; title: string; body: string; version: number };
    locked_by: { name: string | null; until: string } | null;
    lease_until: string | null;
    back: string;
    save_url: string;
}

export default function WikiEdit({ course, activity, page, locked_by, lease_until, back, save_url }: Props) {
    const t = useT();

    return (
        <AppLayout title={`${t('collaboration.wiki.editing', { title: page.title })} — ${course.title}`}>
            <div className="mb-4">
                <Link
                    href={back}
                    className="inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
                >
                    <ArrowLeft className="h-4 w-4" aria-hidden="true" /> {activity.title}
                </Link>
            </div>
            <h1 className="mb-4 font-serif text-[1.75rem] leading-[1.2] font-semibold">
                {t('collaboration.wiki.editing', { title: page.title })}
            </h1>
            {locked_by ? (
                <div
                    role="alert"
                    className="mb-4 flex items-center gap-2 rounded-md border border-warning/25 bg-warning-soft p-3 text-sm text-foreground"
                >
                    <Lock className="h-4 w-4" aria-hidden="true" />
                    {t('collaboration.wiki.locked', {
                        name: locked_by.name ?? '—',
                        until: formatDateTime(locked_by.until),
                    })}
                </div>
            ) : lease_until ? (
                <p className="mb-4 text-xs text-muted-foreground">
                    {t('collaboration.wiki.lease', { until: formatDateTime(lease_until) })}
                </p>
            ) : null}
            <Form action={save_url} method="put" className="grid max-w-3xl gap-4">
                {({ errors, processing }) => (
                    <>
                        <input type="hidden" name="version" value={page.version} />
                        <Field
                            label={t('collaboration.wiki.content')}
                            htmlFor="wiki-body"
                            error={errors.body}
                            hint={t('collaboration.wiki.syntax_hint')}
                        >
                            <Textarea
                                id="wiki-body"
                                name="body"
                                rows={18}
                                defaultValue={page.body}
                                disabled={!!locked_by}
                                className="font-mono text-sm"
                            />
                        </Field>
                        <Field label={t('collaboration.wiki.note')} htmlFor="wiki-note" error={errors.note}>
                            <Input id="wiki-note" name="note" disabled={!!locked_by} />
                        </Field>
                        <div className="flex gap-2">
                            <Button type="submit" disabled={processing || !!locked_by}>
                                {t('collaboration.wiki.save_page')}
                            </Button>
                            <Button
                                variant="ghost"
                                onClick={() => router.delete(`${save_url}/lock`)}
                                disabled={processing}
                            >
                                {t('common.cancel')}
                            </Button>
                        </div>
                    </>
                )}
            </Form>
        </AppLayout>
    );
}
