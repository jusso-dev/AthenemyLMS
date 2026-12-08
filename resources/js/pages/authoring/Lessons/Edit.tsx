import { Form, Link, router } from '@inertiajs/react';
import { ArrowLeft, ExternalLink, Link2, Paperclip, Trash2, Upload, Video } from 'lucide-react';
import { useState } from 'react';

import { CourseNav } from '@/components/authoring/course-nav';
import { Markdown, xsrfToken } from '@/components/authoring/markdown';
import type { Course } from '@/components/authoring/types';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input, Textarea } from '@/components/ui/form';
import AppLayout from '@/layouts/app-layout';
import { cn } from '@/lib/utils';

interface Lesson {
    id: number;
    section_id: number;
    title: string;
    slug: string;
    content: string | null;
    video_url: string | null;
    video_provider: string | null;
    video_mime_type: string | null;
    video_bytes: number | null;
    duration_minutes: number;
    preview: boolean;
    visible: boolean;
    available_from: string | null;
}

interface Resource {
    id: number;
    title: string;
    file_url: string;
    file_type: string | null;
    file_size: number | null;
}

interface Props {
    course: Course;
    section: { id: number; title: string };
    lesson: Lesson;
    resources: Resource[];
    video_src: string | null;
    direct_video_upload: boolean;
}

function toLocalInput(value: string | null) {
    if (!value) return '';
    const date = new Date(value);
    const offset = date.getTimezoneOffset() * 60_000;
    return new Date(date.getTime() - offset).toISOString().slice(0, 16);
}

function toIso(local: string) {
    return local ? new Date(local).toISOString().replace(/\.\d{3}Z$/, 'Z') : '';
}

function formatBytes(bytes: number | null) {
    if (!bytes) return '';
    const units = ['B', 'KB', 'MB', 'GB'];
    let value = bytes;
    let unit = 0;
    while (value >= 1024 && unit < units.length - 1) {
        value /= 1024;
        unit += 1;
    }
    return `${value.toFixed(unit === 0 ? 0 : 1)} ${units[unit]}`;
}

function embedUrl(url: string, provider: string | null) {
    if (provider === 'youtube') {
        const match = /(?:v=|youtu\.be\/|embed\/|shorts\/)([\w-]{6,})/.exec(url);
        return match ? `https://www.youtube-nocookie.com/embed/${match[1]}` : null;
    }
    if (provider === 'vimeo') {
        const match = /vimeo\.com\/(?:video\/)?(\d+)/.exec(url);
        return match ? `https://player.vimeo.com/video/${match[1]}` : null;
    }
    return null;
}

export default function EditLesson({ course, section, lesson, resources, video_src, direct_video_upload }: Props) {
    const base = `/dashboard/courses/${course.slug}`;
    const lessonBase = `${base}/lessons/${lesson.id}`;
    const [content, setContent] = useState(lesson.content ?? '');
    const [tab, setTab] = useState<'write' | 'preview' | 'split'>('split');
    const [availableFrom, setAvailableFrom] = useState(toLocalInput(lesson.available_from));
    const [videoMode, setVideoMode] = useState<'url' | 'upload'>(lesson.video_provider === 'upload' ? 'upload' : 'url');
    const [resourceMode, setResourceMode] = useState<'file' | 'url'>('file');
    const hasVideo = Boolean(video_src);
    const embed = lesson.video_url ? embedUrl(lesson.video_url, lesson.video_provider) : null;

    return (
        <AppLayout title={`${lesson.title} · Lesson`} wide>
            <div className="mx-auto max-w-7xl">
                <CourseNav course={course} />
                <Link
                    href={`${base}/curriculum`}
                    className="mb-4 inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
                >
                    <ArrowLeft className="h-4 w-4" aria-hidden="true" /> {section.title}
                </Link>

                <div className="grid gap-6 xl:grid-cols-[1fr_22rem]">
                    <Form
                        action={lessonBase}
                        method="put"
                        className="grid content-start gap-6"
                        options={{ preserveScroll: true }}
                        transform={(data) => ({ ...data, content, available_from: toIso(availableFrom) })}
                    >
                        {({ errors, processing, isDirty }) => (
                            <>
                                <Card>
                                    <CardContent className="grid gap-4 pt-6 sm:grid-cols-2">
                                        <Field
                                            label="Lesson title"
                                            htmlFor="title"
                                            error={errors.title}
                                            className="sm:col-span-2"
                                        >
                                            <Input
                                                id="title"
                                                name="title"
                                                defaultValue={lesson.title}
                                                required
                                                maxLength={255}
                                            />
                                        </Field>
                                        <Field label="URL slug" htmlFor="slug" error={errors.slug}>
                                            <Input
                                                id="slug"
                                                name="slug"
                                                defaultValue={lesson.slug}
                                                required
                                                pattern="[a-z0-9]+(-[a-z0-9]+)*"
                                            />
                                        </Field>
                                        <Field
                                            label="Duration (minutes)"
                                            htmlFor="duration_minutes"
                                            error={errors.duration_minutes}
                                        >
                                            <Input
                                                id="duration_minutes"
                                                name="duration_minutes"
                                                type="number"
                                                min={0}
                                                max={1440}
                                                defaultValue={lesson.duration_minutes}
                                            />
                                        </Field>
                                        <Field
                                            label="Available from"
                                            htmlFor="available_from"
                                            error={errors.available_from}
                                            hint="Leave blank to open immediately. Uses your local time."
                                        >
                                            <Input
                                                id="available_from"
                                                type="datetime-local"
                                                value={availableFrom}
                                                onChange={(event) => setAvailableFrom(event.target.value)}
                                            />
                                        </Field>
                                        <div className="grid content-end gap-2 pb-1">
                                            <Checkbox
                                                name="visible"
                                                value="1"
                                                defaultChecked={lesson.visible}
                                                label="Visible to learners"
                                            />
                                            <Checkbox
                                                name="preview"
                                                value="1"
                                                defaultChecked={lesson.preview}
                                                label="Free preview (no enrolment needed)"
                                            />
                                        </div>
                                    </CardContent>
                                </Card>

                                <Card>
                                    <CardHeader className="flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
                                        <div className="min-w-0">
                                            <CardTitle className="text-base">Lesson notes</CardTitle>
                                            <CardDescription>
                                                Markdown with tables, task lists (- [ ]), ~~strikethrough~~, footnotes
                                                ([^1]), images, and ```language code blocks.
                                            </CardDescription>
                                        </div>
                                        <div
                                            role="tablist"
                                            aria-label="Editor view"
                                            className="flex self-start rounded-md border p-0.5 sm:self-auto"
                                        >
                                            {(['write', 'split', 'preview'] as const).map((value) => (
                                                <button
                                                    key={value}
                                                    type="button"
                                                    role="tab"
                                                    aria-selected={tab === value}
                                                    onClick={() => setTab(value)}
                                                    className={cn(
                                                        'rounded px-2.5 py-1 text-xs font-medium capitalize text-muted-foreground',
                                                        tab === value && 'bg-foreground text-background',
                                                    )}
                                                >
                                                    {value}
                                                </button>
                                            ))}
                                        </div>
                                    </CardHeader>
                                    <CardContent>
                                        <div className={cn('grid gap-4', tab === 'split' && 'lg:grid-cols-2')}>
                                            <div className={cn(tab === 'preview' && 'hidden')}>
                                                <label htmlFor="content" className="sr-only">
                                                    Lesson content (Markdown)
                                                </label>
                                                <Textarea
                                                    id="content"
                                                    value={content}
                                                    onChange={(event) => setContent(event.target.value)}
                                                    rows={22}
                                                    className="font-mono text-sm leading-relaxed"
                                                    placeholder={'# Welcome\n\nWrite the lesson here…'}
                                                />
                                                {errors.content ? (
                                                    <p className="mt-1 text-sm text-destructive">{errors.content}</p>
                                                ) : null}
                                                <p className="mt-1 text-xs text-muted-foreground tabular-nums">
                                                    {content.length.toLocaleString()} characters
                                                </p>
                                            </div>
                                            <div
                                                className={cn(
                                                    'min-h-64 rounded-md border bg-background p-4',
                                                    tab === 'write' && 'hidden',
                                                )}
                                                aria-label="Preview"
                                                aria-live="off"
                                            >
                                                <Markdown source={content} endpoint={`${base}/lesson-previews`} />
                                            </div>
                                        </div>
                                    </CardContent>
                                </Card>

                                <div className="flex items-center justify-between gap-3">
                                    <Button
                                        variant="ghost"
                                        className="text-destructive"
                                        onClick={() => {
                                            if (
                                                confirm(
                                                    `Delete the lesson “${lesson.title}”? Learner progress for it is removed.`,
                                                )
                                            ) {
                                                router.delete(lessonBase);
                                            }
                                        }}
                                    >
                                        <Trash2 className="h-4 w-4" aria-hidden="true" /> Delete lesson
                                    </Button>
                                    <Button type="submit" disabled={processing}>
                                        {processing
                                            ? 'Saving…'
                                            : isDirty || content !== (lesson.content ?? '')
                                              ? 'Save lesson'
                                              : 'Saved'}
                                    </Button>
                                </div>
                            </>
                        )}
                    </Form>

                    <aside className="grid content-start gap-6">
                        <Card>
                            <CardHeader>
                                <CardTitle className="flex items-center gap-2 text-base">
                                    <Video className="h-4 w-4" aria-hidden="true" /> Video
                                </CardTitle>
                                {hasVideo ? (
                                    <CardDescription className="flex flex-wrap items-center gap-2">
                                        <Badge variant="outline">{lesson.video_provider}</Badge>
                                        {lesson.video_bytes ? <span>{formatBytes(lesson.video_bytes)}</span> : null}
                                    </CardDescription>
                                ) : (
                                    <CardDescription>
                                        Optional. YouTube, Vimeo, a direct video URL, or an upload.
                                    </CardDescription>
                                )}
                            </CardHeader>
                            <CardContent className="grid gap-4">
                                {video_src ? (
                                    embed ? (
                                        <iframe
                                            src={embed}
                                            title={`${lesson.title} video`}
                                            className="aspect-video w-full rounded-md border"
                                            allow="encrypted-media; picture-in-picture; fullscreen"
                                            sandbox="allow-scripts allow-same-origin allow-presentation"
                                        />
                                    ) : (
                                        <video
                                            src={video_src}
                                            controls
                                            preload="metadata"
                                            className="aspect-video w-full rounded-md border bg-black"
                                        />
                                    )
                                ) : null}

                                <div
                                    role="tablist"
                                    aria-label="Video source"
                                    className="flex self-start rounded-md border p-0.5 sm:self-auto"
                                >
                                    {(['url', 'upload'] as const).map((mode) => (
                                        <button
                                            key={mode}
                                            type="button"
                                            role="tab"
                                            aria-selected={videoMode === mode}
                                            onClick={() => setVideoMode(mode)}
                                            className={cn(
                                                'flex-1 rounded px-2 py-1 text-xs font-medium text-muted-foreground',
                                                videoMode === mode && 'bg-foreground text-background',
                                            )}
                                        >
                                            {mode === 'url' ? 'Link' : 'Upload'}
                                        </button>
                                    ))}
                                </div>

                                {videoMode === 'upload' && direct_video_upload ? (
                                    <DirectVideoUpload lessonBase={lessonBase} hasVideo={hasVideo} />
                                ) : (
                                    <Form
                                        action={`${lessonBase}/video`}
                                        method="post"
                                        className="grid gap-3"
                                        options={{ preserveScroll: true }}
                                        errorBag="video"
                                        resetOnSuccess
                                    >
                                        {({ errors, processing, progress }) => (
                                            <>
                                                <input type="hidden" name="_form" value="video" />
                                                {videoMode === 'url' ? (
                                                    <Field
                                                        label="Video URL"
                                                        htmlFor="video_url"
                                                        error={errors.video_url}
                                                    >
                                                        <Input
                                                            id="video_url"
                                                            name="video_url"
                                                            type="url"
                                                            placeholder="https://www.youtube.com/watch?v=…"
                                                            defaultValue={
                                                                lesson.video_provider !== 'upload'
                                                                    ? (lesson.video_url ?? '')
                                                                    : ''
                                                            }
                                                        />
                                                    </Field>
                                                ) : (
                                                    <Field
                                                        label="Video file"
                                                        htmlFor="video"
                                                        error={errors.video}
                                                        hint="MP4, WebM, or MOV up to 512 MB."
                                                    >
                                                        <Input
                                                            id="video"
                                                            name="video"
                                                            type="file"
                                                            accept="video/*"
                                                            className="py-2"
                                                        />
                                                    </Field>
                                                )}
                                                {progress ? (
                                                    <progress
                                                        value={progress.percentage}
                                                        max={100}
                                                        className="w-full"
                                                        aria-label="Upload progress"
                                                    />
                                                ) : null}
                                                <div className="flex gap-2">
                                                    <Button type="submit" size="sm" disabled={processing}>
                                                        <Upload className="h-4 w-4" aria-hidden="true" />{' '}
                                                        {processing ? 'Saving…' : 'Save video'}
                                                    </Button>
                                                    {hasVideo ? <RemoveVideo lessonBase={lessonBase} /> : null}
                                                </div>
                                            </>
                                        )}
                                    </Form>
                                )}
                            </CardContent>
                        </Card>

                        <Card>
                            <CardHeader>
                                <CardTitle className="flex items-center gap-2 text-base">
                                    <Paperclip className="h-4 w-4" aria-hidden="true" /> Resources
                                </CardTitle>
                                <CardDescription>Handouts, slides, or links learners can open.</CardDescription>
                            </CardHeader>
                            <CardContent className="grid gap-4">
                                {resources.length > 0 ? (
                                    <ul className="grid gap-2">
                                        {resources.map((resource) => (
                                            <li
                                                key={resource.id}
                                                className="flex items-center gap-2 rounded-md border px-3 py-2 text-sm"
                                            >
                                                {resource.file_type === 'link' ? (
                                                    <Link2
                                                        className="h-4 w-4 shrink-0 text-muted-foreground"
                                                        aria-hidden="true"
                                                    />
                                                ) : (
                                                    <Paperclip
                                                        className="h-4 w-4 shrink-0 text-muted-foreground"
                                                        aria-hidden="true"
                                                    />
                                                )}
                                                <a
                                                    href={resource.file_url}
                                                    target="_blank"
                                                    rel="noopener noreferrer"
                                                    className="min-w-0 flex-1 truncate hover:underline"
                                                >
                                                    {resource.title}
                                                    <ExternalLink className="ml-1 inline h-3 w-3" aria-hidden="true" />
                                                </a>
                                                {resource.file_size ? (
                                                    <span className="text-xs text-muted-foreground">
                                                        {formatBytes(resource.file_size)}
                                                    </span>
                                                ) : null}
                                                <button
                                                    type="button"
                                                    aria-label={`Remove ${resource.title}`}
                                                    className="rounded p-1 text-muted-foreground hover:bg-muted hover:text-destructive"
                                                    onClick={() =>
                                                        router.delete(`${lessonBase}/resources/${resource.id}`, {
                                                            preserveScroll: true,
                                                        })
                                                    }
                                                >
                                                    <Trash2 className="h-4 w-4" />
                                                </button>
                                            </li>
                                        ))}
                                    </ul>
                                ) : null}

                                <Form
                                    action={`${lessonBase}/resources`}
                                    method="post"
                                    className="grid gap-3"
                                    options={{ preserveScroll: true }}
                                    errorBag="resource"
                                    resetOnSuccess
                                >
                                    {({ errors, processing }) => (
                                        <>
                                            <input type="hidden" name="_form" value="resource" />
                                            <Field label="Title" htmlFor="resource_title" error={errors.title}>
                                                <Input id="resource_title" name="title" required maxLength={255} />
                                            </Field>
                                            <div
                                                role="tablist"
                                                aria-label="Resource type"
                                                className="flex self-start rounded-md border p-0.5 sm:self-auto"
                                            >
                                                {(['file', 'url'] as const).map((mode) => (
                                                    <button
                                                        key={mode}
                                                        type="button"
                                                        role="tab"
                                                        aria-selected={resourceMode === mode}
                                                        onClick={() => setResourceMode(mode)}
                                                        className={cn(
                                                            'flex-1 rounded px-2 py-1 text-xs font-medium text-muted-foreground',
                                                            resourceMode === mode && 'bg-foreground text-background',
                                                        )}
                                                    >
                                                        {mode === 'file' ? 'File' : 'Link'}
                                                    </button>
                                                ))}
                                            </div>
                                            {resourceMode === 'file' ? (
                                                <Field
                                                    label="File"
                                                    htmlFor="resource_file"
                                                    error={errors.file}
                                                    hint="PDF, Office, images, audio, video, ZIP, EPUB · 50 MB max."
                                                >
                                                    <Input
                                                        id="resource_file"
                                                        name="file"
                                                        type="file"
                                                        className="py-2"
                                                    />
                                                </Field>
                                            ) : (
                                                <Field label="URL" htmlFor="resource_url" error={errors.url}>
                                                    <Input
                                                        id="resource_url"
                                                        name="url"
                                                        type="url"
                                                        placeholder="https://"
                                                    />
                                                </Field>
                                            )}
                                            <div>
                                                <Button type="submit" size="sm" variant="outline" disabled={processing}>
                                                    Add resource
                                                </Button>
                                            </div>
                                        </>
                                    )}
                                </Form>
                            </CardContent>
                        </Card>
                    </aside>
                </div>
            </div>
        </AppLayout>
    );
}

function RemoveVideo({ lessonBase }: { lessonBase: string }) {
    return (
        <Button
            size="sm"
            variant="ghost"
            onClick={() => router.delete(`${lessonBase}/video`, { preserveScroll: true })}
        >
            Remove
        </Button>
    );
}

const DIRECT_TYPES = ['video/mp4', 'video/quicktime', 'video/webm', 'video/ogg', 'video/x-m4v'];

/**
 * Uploads large videos straight to object storage: the app signs a PUT, the browser sends the
 * file to the bucket, then the app checks the stored object's size and type before saving it.
 */
function DirectVideoUpload({ lessonBase, hasVideo }: { lessonBase: string; hasVideo: boolean }) {
    const [file, setFile] = useState<File | null>(null);
    const [percent, setPercent] = useState<number | null>(null);
    const [error, setError] = useState<string | null>(null);

    const upload = async () => {
        if (!file) return;
        setError(null);
        const contentType = file.type || 'video/mp4';
        if (!DIRECT_TYPES.includes(contentType)) {
            setError('Choose an MP4, MOV, WebM, or Ogg video.');
            return;
        }

        try {
            const response = await fetch(`${lessonBase}/video/uploads`, {
                method: 'POST',
                credentials: 'same-origin',
                headers: {
                    Accept: 'application/json',
                    'Content-Type': 'application/json',
                    'X-XSRF-TOKEN': xsrfToken(),
                },
                body: JSON.stringify({ content_type: contentType, size: file.size }),
            });
            if (!response.ok) {
                const body = (await response.json().catch(() => null)) as { errors?: Record<string, string[]> } | null;
                throw new Error(Object.values(body?.errors ?? {})[0]?.[0] ?? 'The upload could not be started.');
            }
            const signed = (await response.json()) as {
                url: string;
                method: string;
                headers: Record<string, string>;
                token: string;
            };

            setPercent(0);
            await new Promise<void>((resolve, reject) => {
                const request = new XMLHttpRequest();
                request.open(signed.method, signed.url);
                Object.entries(signed.headers).forEach(([name, value]) => request.setRequestHeader(name, value));
                request.upload.onprogress = (event) => {
                    if (event.lengthComputable) setPercent(Math.round((event.loaded / event.total) * 100));
                };
                request.onload = () =>
                    request.status >= 200 && request.status < 300
                        ? resolve()
                        : reject(new Error('Storage rejected the upload.'));
                request.onerror = () => reject(new Error('The upload was interrupted. Check your connection.'));
                request.send(file);
            });

            router.post(
                `${lessonBase}/video`,
                { upload_token: signed.token },
                {
                    preserveScroll: true,
                    errorBag: 'video',
                    onError: (errors) => setError(errors.video ?? 'The video could not be saved.'),
                    onFinish: () => setPercent(null),
                },
            );
        } catch (failure) {
            setPercent(null);
            setError((failure as Error).message);
        }
    };

    return (
        <div className="grid gap-3">
            <Field
                label="Video file"
                htmlFor="video_direct"
                error={error ?? undefined}
                hint="MP4, WebM, or MOV up to 5 GB. Uploads straight to storage."
            >
                <Input
                    id="video_direct"
                    type="file"
                    accept="video/mp4,video/quicktime,video/webm,video/ogg,video/x-m4v"
                    className="py-2"
                    onChange={(event) => setFile(event.target.files?.[0] ?? null)}
                />
            </Field>
            {percent !== null ? (
                <progress value={percent} max={100} className="w-full" aria-label="Upload progress" />
            ) : null}
            <div className="flex gap-2">
                <Button type="button" size="sm" disabled={!file || percent !== null} onClick={upload}>
                    <Upload className="h-4 w-4" aria-hidden="true" />{' '}
                    {percent !== null ? `Uploading ${percent}%` : 'Upload video'}
                </Button>
                {hasVideo ? <RemoveVideo lessonBase={lessonBase} /> : null}
            </div>
        </div>
    );
}
