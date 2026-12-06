import { Form, Link, router } from '@inertiajs/react';
import { Bell, BellOff, CheckCircle2, EyeOff, Lock, Pin, Users } from 'lucide-react';
import { useState } from 'react';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Checkbox, Field, Textarea } from '@/components/ui/form';
import { PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { cn, formatDateTime } from '@/lib/utils';

interface Post {
    id: number;
    parent_id: number | null;
    author_id: number;
    author_name: string;
    html: string | null;
    body: string | null;
    hidden: boolean;
    is_answer: boolean;
    unread: boolean;
    created_at: string;
    edited: boolean;
    can_edit: boolean;
}

interface Props {
    course: { id: number; title: string; slug: string };
    thread: { id: number; title: string; pinned: boolean; locked: boolean; author_id: number };
    posts: Post[];
    membership: { learner: boolean; manager: boolean };
    can_reply: boolean;
    can_mark_answer: boolean;
    current_user_id: number;
    following: boolean;
    cohort_name: string | null;
    group_name?: string | null;
}

export default function Thread({
    course,
    thread,
    posts,
    membership,
    can_reply,
    can_mark_answer,
    following,
    cohort_name,
    group_name,
}: Props) {
    const base = `/learn/${course.slug}/discussions/${thread.id}`;
    const [opening, ...replies] = posts;
    const topLevel = replies.filter((post) => post.parent_id === null || post.parent_id === opening?.id);
    const children = (id: number) => replies.filter((post) => post.parent_id === id && id !== opening?.id);

    return (
        <AppLayout title={thread.title}>
            <nav aria-label="Breadcrumb" className="mb-2 text-sm">
                <Link href={`/learn/${course.slug}/discussions`} className="text-primary hover:underline">
                    ← {course.title} discussions
                </Link>
            </nav>
            <PageHeader
                title={thread.title}
                actions={
                    <div className="flex flex-wrap items-center gap-2">
                        {group_name ? (
                            <Badge variant="secondary">
                                <Users className="mr-1 h-3 w-3" aria-hidden="true" /> {group_name}
                            </Badge>
                        ) : null}
                        {cohort_name ? (
                            <Badge variant="outline">
                                <Users className="mr-1 h-3 w-3" aria-hidden="true" /> {cohort_name} only
                            </Badge>
                        ) : null}
                        <Form
                            action={`${base}/subscription`}
                            method={following ? 'delete' : 'post'}
                            options={{ preserveScroll: true }}
                        >
                            {({ processing }) => (
                                <Button type="submit" size="sm" variant="outline" disabled={processing}>
                                    {following ? (
                                        <>
                                            <BellOff className="h-4 w-4" aria-hidden="true" /> Unfollow
                                        </>
                                    ) : (
                                        <>
                                            <Bell className="h-4 w-4" aria-hidden="true" /> Follow thread
                                        </>
                                    )}
                                </Button>
                            )}
                        </Form>
                        {thread.pinned ? (
                            <Badge variant="gold">
                                <Pin className="mr-1 h-3 w-3" aria-hidden="true" /> Pinned
                            </Badge>
                        ) : null}
                        {thread.locked ? (
                            <Badge variant="secondary">
                                <Lock className="mr-1 h-3 w-3" aria-hidden="true" /> Locked
                            </Badge>
                        ) : null}
                    </div>
                }
            />

            {membership.manager ? (
                <Card className="mb-6">
                    <CardContent className="pt-6">
                        <Form
                            action={base}
                            method="put"
                            className="flex flex-wrap items-center gap-4"
                            options={{ preserveScroll: true }}
                        >
                            <Checkbox name="pinned" value="1" defaultChecked={thread.pinned} label="Pin to top" />
                            <Checkbox
                                name="locked"
                                value="1"
                                defaultChecked={thread.locked}
                                label="Lock (no new replies)"
                            />
                            <Button type="submit" size="sm" variant="outline">
                                Save moderation settings
                            </Button>
                            <Button
                                type="button"
                                size="sm"
                                variant="destructive"
                                onClick={() => {
                                    if (confirm('Delete this thread and all replies?')) router.delete(base);
                                }}
                            >
                                Delete thread
                            </Button>
                        </Form>
                    </CardContent>
                </Card>
            ) : null}

            <ol className="grid gap-4">
                {opening ? (
                    <li>
                        <PostCard post={opening} base={base} manager={membership.manager} canMarkAnswer={false} />
                    </li>
                ) : null}
                {topLevel.map((post) => (
                    <li key={post.id} className="grid gap-3">
                        <PostCard
                            post={post}
                            base={base}
                            manager={membership.manager}
                            canMarkAnswer={can_mark_answer}
                            canReply={can_reply}
                        />
                        {children(post.id).length > 0 ? (
                            <ol className="ml-6 grid gap-3 border-l pl-4">
                                {children(post.id).map((child) => (
                                    <li key={child.id}>
                                        <PostCard
                                            post={child}
                                            base={base}
                                            manager={membership.manager}
                                            canMarkAnswer={can_mark_answer}
                                        />
                                    </li>
                                ))}
                            </ol>
                        ) : null}
                    </li>
                ))}
            </ol>

            {can_reply ? (
                <Card className="mt-6">
                    <CardContent className="pt-6">
                        <ReplyForm base={base} />
                    </CardContent>
                </Card>
            ) : (
                <p className="mt-6 flex items-center gap-2 text-sm text-muted-foreground">
                    <Lock className="h-4 w-4" aria-hidden="true" /> This thread is locked.
                </p>
            )}
        </AppLayout>
    );
}

function ReplyForm({ base, parentId, onDone }: { base: string; parentId?: number; onDone?: () => void }) {
    const id = parentId ? `reply-${parentId}` : 'reply';
    return (
        <Form
            action={`${base}/posts`}
            method="post"
            className="grid gap-3"
            resetOnSuccess
            options={{ preserveScroll: true }}
            onSuccess={onDone}
        >
            {({ errors, processing }) => (
                <>
                    {parentId ? <input type="hidden" name="parent_id" value={parentId} /> : null}
                    <Field
                        label={parentId ? 'Your reply' : 'Add a reply'}
                        htmlFor={id}
                        error={errors.body}
                        hint="Markdown supported."
                    >
                        <Textarea id={id} name="body" rows={parentId ? 3 : 5} required />
                    </Field>
                    <div>
                        <Button type="submit" size="sm" disabled={processing}>
                            Post reply
                        </Button>
                    </div>
                </>
            )}
        </Form>
    );
}

function PostCard({
    post,
    base,
    manager,
    canMarkAnswer,
    canReply,
}: {
    post: Post;
    base: string;
    manager: boolean;
    canMarkAnswer: boolean;
    canReply?: boolean;
}) {
    const [editing, setEditing] = useState(false);
    const [replying, setReplying] = useState(false);
    const postUrl = `${base}/posts/${post.id}`;

    return (
        <article
            className={cn(
                'rounded-lg border bg-card p-4',
                post.is_answer && 'border-emerald-400 ring-1 ring-emerald-300',
                post.hidden && 'opacity-70',
            )}
            id={`post-${post.id}`}
            aria-label={`Post by ${post.author_name}`}
        >
            <header className="mb-2 flex flex-wrap items-center gap-2 text-sm">
                <span className="font-medium">{post.author_name}</span>
                <time dateTime={post.created_at} className="text-muted-foreground">
                    {formatDateTime(post.created_at)}
                </time>
                {post.edited ? <span className="text-xs text-muted-foreground">(edited)</span> : null}
                {post.unread ? <Badge variant="gold">New</Badge> : null}
                {post.is_answer ? (
                    <Badge variant="success">
                        <CheckCircle2 className="mr-1 h-3 w-3" aria-hidden="true" /> Answer
                    </Badge>
                ) : null}
                {post.hidden ? (
                    <Badge variant="secondary">
                        <EyeOff className="mr-1 h-3 w-3" aria-hidden="true" /> Hidden
                    </Badge>
                ) : null}
            </header>

            {editing && post.body !== null ? (
                <Form
                    action={postUrl}
                    method="put"
                    className="grid gap-2"
                    onSuccess={() => setEditing(false)}
                    options={{ preserveScroll: true }}
                >
                    {({ errors, processing }) => (
                        <>
                            <Field label="Edit post" htmlFor={`edit-${post.id}`} error={errors.body}>
                                <Textarea
                                    id={`edit-${post.id}`}
                                    name="body"
                                    defaultValue={post.body ?? ''}
                                    rows={4}
                                    required
                                />
                            </Field>
                            <div className="flex gap-2">
                                <Button type="submit" size="sm" disabled={processing}>
                                    Save
                                </Button>
                                <Button type="button" size="sm" variant="ghost" onClick={() => setEditing(false)}>
                                    Cancel
                                </Button>
                            </div>
                        </>
                    )}
                </Form>
            ) : post.html !== null ? (
                <div className="prose-lesson text-sm" dangerouslySetInnerHTML={{ __html: post.html }} />
            ) : (
                <p className="text-sm text-muted-foreground italic">This post was hidden by a moderator.</p>
            )}

            <footer className="mt-3 flex flex-wrap gap-2">
                {canReply && !editing ? (
                    <Button
                        size="sm"
                        variant="ghost"
                        onClick={() => setReplying((value) => !value)}
                        aria-expanded={replying}
                    >
                        Reply
                    </Button>
                ) : null}
                {post.can_edit && !editing ? (
                    <Button size="sm" variant="ghost" onClick={() => setEditing(true)}>
                        Edit
                    </Button>
                ) : null}
                {canMarkAnswer && !post.hidden ? (
                    <Button
                        size="sm"
                        variant="ghost"
                        onClick={() =>
                            post.is_answer
                                ? router.delete(`${postUrl}/answer`, { preserveScroll: true })
                                : router.post(`${postUrl}/answer`, {}, { preserveScroll: true })
                        }
                    >
                        {post.is_answer ? 'Unmark answer' : 'Mark as answer'}
                    </Button>
                ) : null}
                {manager ? (
                    <Button
                        size="sm"
                        variant="ghost"
                        onClick={() =>
                            post.hidden
                                ? router.delete(`${postUrl}/hidden`, { preserveScroll: true })
                                : router.post(`${postUrl}/hidden`, {}, { preserveScroll: true })
                        }
                    >
                        {post.hidden ? 'Restore' : 'Hide'}
                    </Button>
                ) : null}
            </footer>

            {replying ? (
                <div className="mt-3 border-t pt-3">
                    <ReplyForm base={base} parentId={post.id} onDone={() => setReplying(false)} />
                </div>
            ) : null}
        </article>
    );
}
