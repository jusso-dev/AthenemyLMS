import { Link, router } from '@inertiajs/react';
import { CalendarClock, CheckCircle2, ChevronDown, Circle, Eye, FileText, Lock, PlayCircle } from 'lucide-react';
import { useState } from 'react';

import { ActivityIcon } from '@/components/course_structure/activity-icon';
import { cn, formatDate } from '@/lib/utils';

export interface OutlineLesson {
    id: number;
    title: string;
    duration_minutes: number;
    preview: boolean;
    has_video: boolean;
    completed: boolean;
    available?: boolean;
}

export interface OutlineActivity {
    id: number;
    kind: string;
    icon: string;
    kind_label: string;
    ref_id: number | null;
    title: string;
    detail: string | null;
    url: string;
    indent: number;
    tracked: boolean;
    manual: boolean;
    completed: boolean;
    completion_hint: string | null;
    expected_at: string | null;
    overdue: boolean;
    available: boolean;
    reason: string | null;
    preview: boolean;
    has_video: boolean;
    duration_minutes: number;
}

export interface OutlineSection {
    id: number;
    title: string;
    summary: string | null;
    starts_at?: string | null;
    ends_at?: string | null;
    available?: boolean;
    reason?: string | null;
    tracked?: number;
    completed?: number;
    lessons: OutlineLesson[];
    activities?: OutlineActivity[];
}

type Mode = 'catalog' | 'learner' | 'preview';

/**
 * The course outline. Learners see every activity kind with completion ticks, lock reasons and
 * collapsible sections showing progress; the catalogue and previews list lessons only.
 */
export function Curriculum({
    sections,
    courseSlug,
    mode,
    currentLessonId,
    compact = false,
    collapsible = false,
}: {
    sections: OutlineSection[];
    courseSlug: string;
    mode: Mode;
    currentLessonId?: number;
    compact?: boolean;
    collapsible?: boolean;
}) {
    return (
        <ol className={cn('flex flex-col', compact ? 'gap-4' : 'gap-6')}>
            {sections.map((section, sectionIndex) => (
                <SectionBlock
                    key={section.id}
                    section={section}
                    index={sectionIndex}
                    courseSlug={courseSlug}
                    mode={mode}
                    currentLessonId={currentLessonId}
                    compact={compact}
                    collapsible={collapsible}
                />
            ))}
        </ol>
    );
}

function SectionBlock({
    section,
    index,
    courseSlug,
    mode,
    currentLessonId,
    compact,
    collapsible,
}: {
    section: OutlineSection;
    index: number;
    courseSlug: string;
    mode: Mode;
    currentLessonId?: number;
    compact: boolean;
    collapsible: boolean;
}) {
    const learner = mode === 'learner' && section.activities !== undefined;
    const tracked = section.tracked ?? 0;
    const done = section.completed ?? 0;
    const containsCurrent = section.lessons.some((lesson) => lesson.id === currentLessonId);
    const [open, setOpen] = useState(!collapsible || containsCurrent || (tracked > 0 ? done < tracked : true));
    const headingId = `section-${section.id}-heading`;
    const dates =
        section.starts_at && section.ends_at
            ? `${formatDate(section.starts_at)} – ${formatDate(section.ends_at)}`
            : null;

    const heading = (
        <>
            <span className={cn('font-semibold', compact ? 'text-sm' : 'text-base')}>
                <span className="mr-2 text-muted-foreground tabular-nums">{index + 1}.</span>
                {section.title}
            </span>
            {learner && tracked > 0 ? (
                <span className="ml-auto shrink-0 text-xs text-muted-foreground tabular-nums">
                    {done}/{tracked} done
                </span>
            ) : null}
        </>
    );

    return (
        <li aria-labelledby={headingId}>
            <div className="mb-2">
                {collapsible ? (
                    <h3 id={headingId}>
                        <button
                            type="button"
                            onClick={() => setOpen(!open)}
                            aria-expanded={open}
                            className="flex w-full items-center gap-2 rounded-md text-left focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
                        >
                            <ChevronDown
                                className={cn('h-4 w-4 shrink-0 transition-transform', !open && '-rotate-90')}
                                aria-hidden="true"
                            />
                            {heading}
                        </button>
                    </h3>
                ) : (
                    <h3 id={headingId} className="flex items-center gap-2">
                        {heading}
                    </h3>
                )}
                {dates ? (
                    <p className="mt-0.5 flex items-center gap-1 text-xs text-muted-foreground">
                        <CalendarClock className="h-3 w-3" aria-hidden="true" /> {dates}
                    </p>
                ) : null}
                {learner && tracked > 0 && collapsible ? (
                    <div
                        className="mt-1.5 h-1 w-full overflow-hidden rounded-full bg-muted"
                        role="progressbar"
                        aria-label={`${section.title} progress`}
                        aria-valuemin={0}
                        aria-valuemax={tracked}
                        aria-valuenow={done}
                    >
                        <div className="h-full bg-gold" style={{ width: `${(done / tracked) * 100}%` }} />
                    </div>
                ) : null}
                {section.summary && !compact && open ? (
                    <p className="mt-1 text-sm text-muted-foreground">{section.summary}</p>
                ) : null}
                {section.available === false && section.reason ? (
                    <p className="mt-1 flex items-center gap-1 text-sm text-muted-foreground">
                        <Lock className="h-3.5 w-3.5" aria-hidden="true" /> {section.reason}
                    </p>
                ) : null}
            </div>
            {open ? (
                <ul className="flex flex-col gap-1.5">
                    {learner
                        ? section.activities!.map((activity) => (
                              <li key={activity.id} style={{ marginLeft: `${activity.indent * 1.25}rem` }}>
                                  <ActivityRow
                                      activity={activity}
                                      courseSlug={courseSlug}
                                      current={activity.kind === 'lesson' && activity.ref_id === currentLessonId}
                                      compact={compact}
                                  />
                              </li>
                          ))
                        : section.lessons.map((lesson) => (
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
                    {(learner ? section.activities!.length : section.lessons.length) === 0 ? (
                        <li className="text-sm text-muted-foreground">Nothing in this section yet.</li>
                    ) : null}
                </ul>
            ) : null}
        </li>
    );
}

function ActivityRow({
    activity,
    courseSlug,
    current,
    compact,
}: {
    activity: OutlineActivity;
    courseSlug: string;
    current: boolean;
    compact: boolean;
}) {
    const [saving, setSaving] = useState(false);
    const className = cn(
        'flex items-center gap-3 rounded-md border px-3 text-sm',
        compact ? 'py-2' : 'py-2.5',
        current ? 'border-primary bg-primary/5 font-medium' : 'bg-card',
        !activity.available && 'bg-muted/50 text-muted-foreground',
    );
    const status = activity.tracked ? (
        activity.completed ? (
            <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-600" aria-hidden="true" />
        ) : (
            <Circle className="h-4 w-4 shrink-0 text-muted-foreground" aria-hidden="true" />
        )
    ) : null;
    const body = (
        <>
            <ActivityIcon name={activity.icon} className="h-4 w-4 shrink-0 text-muted-foreground" />
            <span className="min-w-0 flex-1">
                <span className="block truncate">{activity.title}</span>
                {!compact && (activity.reason || activity.detail || activity.expected_at) ? (
                    <span className="block text-xs text-muted-foreground">
                        {!activity.available && activity.reason ? (
                            activity.reason
                        ) : (
                            <>
                                {activity.detail}
                                {activity.expected_at ? (
                                    <span className={cn(activity.overdue && 'text-destructive')}>
                                        {activity.detail ? ' · ' : ''}
                                        {activity.overdue ? 'Overdue — expected ' : 'Expected by '}
                                        {formatDate(activity.expected_at)}
                                    </span>
                                ) : null}
                            </>
                        )}
                    </span>
                ) : null}
            </span>
            {activity.completed ? <span className="sr-only">(completed)</span> : null}
            {!activity.available ? (
                <Lock className="h-3.5 w-3.5 shrink-0" aria-label={activity.reason ?? 'Not available yet'} />
            ) : null}
            {activity.duration_minutes > 0 && !compact ? (
                <span className="shrink-0 text-xs text-muted-foreground tabular-nums">
                    {activity.duration_minutes} min
                </span>
            ) : null}
        </>
    );

    const toggle =
        activity.tracked && activity.manual && activity.available && activity.kind !== 'lesson' ? (
            <button
                type="button"
                disabled={saving}
                onClick={() => {
                    setSaving(true);
                    const url = `/learn/${courseSlug}/activities/${activity.id}/completion`;
                    const options = { preserveScroll: true, onFinish: () => setSaving(false) };
                    if (activity.completed) router.delete(url, options);
                    else router.post(url, {}, options);
                }}
                className="rounded p-1 hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
                aria-label={
                    activity.completed ? `Mark ${activity.title} as not done` : `Mark ${activity.title} as done`
                }
                aria-pressed={activity.completed}
            >
                {status}
            </button>
        ) : (
            <span
                className="p-1"
                title={activity.tracked ? (activity.completion_hint ?? undefined) : undefined}
                aria-hidden={!activity.tracked}
            >
                {status}
            </span>
        );

    if (!activity.available) {
        return (
            <div className={className} aria-disabled="true">
                {toggle}
                {body}
            </div>
        );
    }

    const linkClass = cn(
        'flex min-w-0 flex-1 items-center gap-3 hover:underline focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none',
    );

    return (
        <div className={className}>
            {toggle}
            {activity.kind === 'url' ? (
                <a href={activity.url} className={linkClass} target="_blank" rel="noopener noreferrer">
                    {body}
                </a>
            ) : (
                <Link href={activity.url} aria-current={current ? 'page' : undefined} className={linkClass}>
                    {body}
                </Link>
            )}
        </div>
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
    const open = (mode === 'learner' || lesson.preview) && lesson.available !== false;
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
