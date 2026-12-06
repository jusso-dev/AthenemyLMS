import { Link } from '@inertiajs/react';
import { CheckCircle2, Circle, Eye, FileText, Lock, PlayCircle } from 'lucide-react';

import { cn } from '@/lib/utils';

export interface OutlineLesson {
    id: number;
    title: string;
    duration_minutes: number;
    preview: boolean;
    has_video: boolean;
    completed: boolean;
}

export interface OutlineSection {
    id: number;
    title: string;
    summary: string | null;
    lessons: OutlineLesson[];
}

type Mode = 'catalog' | 'learner' | 'preview';

export function Curriculum({
    sections,
    courseSlug,
    mode,
    currentLessonId,
    compact = false,
}: {
    sections: OutlineSection[];
    courseSlug: string;
    mode: Mode;
    currentLessonId?: number;
    compact?: boolean;
}) {
    return (
        <ol className={cn('flex flex-col', compact ? 'gap-4' : 'gap-6')}>
            {sections.map((section, sectionIndex) => (
                <li key={section.id}>
                    <div className="mb-2">
                        <h3 className={cn('font-semibold', compact ? 'text-sm' : 'text-base')}>
                            <span className="mr-2 text-muted-foreground tabular-nums">{sectionIndex + 1}.</span>
                            {section.title}
                        </h3>
                        {section.summary && !compact ? (
                            <p className="text-sm text-muted-foreground">{section.summary}</p>
                        ) : null}
                    </div>
                    <ul className="flex flex-col gap-1.5">
                        {section.lessons.map((lesson) => (
                            <li key={lesson.id}>
                                <LessonRow
                                    lesson={lesson}
                                    courseSlug={courseSlug}
                                    mode={mode}
                                    current={lesson.id === currentLessonId}
                                    compact={compact}
                                />
                            </li>
                        ))}
                        {section.lessons.length === 0 ? (
                            <li className="text-sm text-muted-foreground">No lessons in this section yet.</li>
                        ) : null}
                    </ul>
                </li>
            ))}
        </ol>
    );
}

function LessonRow({
    lesson,
    courseSlug,
    mode,
    current,
    compact,
}: {
    lesson: OutlineLesson;
    courseSlug: string;
    mode: Mode;
    current: boolean;
    compact: boolean;
}) {
    const open = mode === 'learner' || lesson.preview;
    const Icon =
        mode === 'learner' ? (lesson.completed ? CheckCircle2 : Circle) : lesson.has_video ? PlayCircle : FileText;
    const body = (
        <>
            <Icon
                className={cn(
                    'h-4 w-4 shrink-0',
                    mode === 'learner' && lesson.completed ? 'text-emerald-600' : 'text-muted-foreground',
                )}
                aria-hidden="true"
            />
            <span className="min-w-0 flex-1 truncate">{lesson.title}</span>
            {mode === 'learner' && lesson.completed ? <span className="sr-only">(completed)</span> : null}
            {mode !== 'learner' && lesson.preview ? (
                <span className="inline-flex items-center gap-1 rounded bg-accent px-1.5 py-0.5 text-xs font-medium text-accent-foreground">
                    <Eye className="h-3 w-3" aria-hidden="true" /> Preview
                </span>
            ) : null}
            {!open ? (
                <Lock className="h-3.5 w-3.5 shrink-0 text-muted-foreground" aria-label="Enrol to unlock" />
            ) : null}
            {lesson.duration_minutes > 0 && !compact ? (
                <span className="shrink-0 text-xs text-muted-foreground tabular-nums">
                    {lesson.duration_minutes} min
                </span>
            ) : null}
        </>
    );
    const className = cn(
        'flex items-center gap-3 rounded-md border px-3 text-sm',
        compact ? 'py-2' : 'py-2.5',
        current ? 'border-primary bg-primary/5 font-medium' : 'bg-card',
    );

    if (!open) return <div className={className}>{body}</div>;

    return (
        <Link
            href={`/learn/${courseSlug}/lessons/${lesson.id}`}
            aria-current={current ? 'page' : undefined}
            className={cn(
                className,
                'hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none',
            )}
        >
            {body}
        </Link>
    );
}
