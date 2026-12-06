import { Form, Link, router } from '@inertiajs/react';
import { Bell, CheckCheck, Settings2 } from 'lucide-react';

import { Button, LinkButton } from '@/components/ui/button';
import { EmptyState, PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { cn, formatDateTime } from '@/lib/utils';
import type { Paginated } from '@/types';

interface NotificationItem {
    id: number;
    title: string | null;
    template: string;
    url: string | null;
    read_at: string | null;
    created_at: string;
}

interface Props {
    notifications: Paginated<NotificationItem>;
    unread_only: boolean;
}

export default function NotificationsIndex({ notifications, unread_only }: Props) {
    const hasUnread = notifications.data.some((item) => !item.read_at);

    const open = (item: NotificationItem) => {
        router.patch(
            `/dashboard/notifications/${item.id}`,
            {},
            {
                preserveScroll: true,
                onSuccess: () => {
                    if (item.url) router.visit(item.url);
                },
            },
        );
    };

    return (
        <AppLayout title="Notifications">
            <PageHeader
                title="Notifications"
                description="Reminders and updates about your learning."
                actions={
                    <>
                        <LinkButton href="/dashboard/notifications/preferences" variant="ghost">
                            <Settings2 className="h-4 w-4" aria-hidden="true" /> Preferences
                        </LinkButton>
                        <Button
                            variant="outline"
                            onClick={() =>
                                router.get('/dashboard/notifications', unread_only ? {} : { unread: 1 }, {
                                    preserveScroll: true,
                                })
                            }
                            aria-pressed={unread_only}
                        >
                            {unread_only ? 'Show all' : 'Unread only'}
                        </Button>
                        {hasUnread ? (
                            <Form action="/dashboard/notifications" method="delete">
                                {({ processing }) => (
                                    <Button type="submit" disabled={processing}>
                                        <CheckCheck className="h-4 w-4" aria-hidden="true" /> Mark all read
                                    </Button>
                                )}
                            </Form>
                        ) : null}
                    </>
                }
            />

            {notifications.data.length === 0 ? (
                <EmptyState
                    icon={<Bell className="h-8 w-8" />}
                    title={unread_only ? "You're all caught up" : 'No notifications yet'}
                    description="We'll let you know about enrolments, reminders, and certificates here."
                />
            ) : (
                <ul className="divide-y rounded-lg border bg-card">
                    {notifications.data.map((item) => (
                        <li
                            key={item.id}
                            className={cn('flex items-start gap-3 px-4 py-3', !item.read_at && 'bg-accent/40')}
                        >
                            <span
                                className={cn(
                                    'mt-1.5 h-2 w-2 shrink-0 rounded-full',
                                    item.read_at ? 'bg-transparent' : 'bg-gold',
                                )}
                                aria-hidden="true"
                            />
                            <div className="min-w-0 flex-1">
                                <button
                                    type="button"
                                    onClick={() => open(item)}
                                    className="text-left font-medium hover:underline"
                                >
                                    {item.title ?? 'Notification'}
                                </button>
                                <div className="text-xs text-muted-foreground">
                                    <span className="sr-only">{item.read_at ? 'Read. ' : 'Unread. '}</span>
                                    {formatDateTime(item.created_at)}
                                </div>
                            </div>
                            {item.read_at ? null : (
                                <Form
                                    action={`/dashboard/notifications/${item.id}`}
                                    method="patch"
                                    options={{ preserveScroll: true }}
                                >
                                    {({ processing }) => (
                                        <Button type="submit" variant="ghost" size="sm" disabled={processing}>
                                            Mark read
                                        </Button>
                                    )}
                                </Form>
                            )}
                        </li>
                    ))}
                </ul>
            )}

            {notifications.last_page > 1 ? (
                <nav aria-label="Pagination" className="mt-4 flex items-center justify-between text-sm">
                    <span className="text-muted-foreground">
                        Page {notifications.current_page} of {notifications.last_page}
                    </span>
                    <div className="flex gap-2">
                        {notifications.current_page > 1 ? (
                            <Link
                                href={`?page=${notifications.current_page - 1}${unread_only ? '&unread=1' : ''}`}
                                className="text-primary hover:underline"
                            >
                                Previous
                            </Link>
                        ) : null}
                        {notifications.current_page < notifications.last_page ? (
                            <Link
                                href={`?page=${notifications.current_page + 1}${unread_only ? '&unread=1' : ''}`}
                                className="text-primary hover:underline"
                            >
                                Next
                            </Link>
                        ) : null}
                    </div>
                </nav>
            ) : null}
        </AppLayout>
    );
}
