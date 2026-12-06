import { Form, Link, router, usePage } from '@inertiajs/react';
import { Flag, LogOut, MessageSquare, Search, ShieldOff, Users } from 'lucide-react';
import { type FormEvent, useEffect, useRef, useState } from 'react';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input, InputError, Textarea } from '@/components/ui/form';
import { EmptyState, PageHeader } from '@/components/ui/misc';
import { useT } from '@/i18n';
import AppLayout from '@/layouts/app-layout';
import { cn, formatDateTime } from '@/lib/utils';
import type { SharedProps } from '@/types';

interface Contact {
    id: number;
    name: string;
    email: string;
    image_url: string | null;
}

interface ConversationSummary {
    id: number;
    kind: 'direct' | 'group';
    title: string;
    participants: Contact[];
    last_message: string | null;
    last_message_at: string | null;
    unread: number;
}

interface MessageView {
    id: number;
    body: string;
    sender: Contact;
    mine: boolean;
    created_at: string;
}

interface Props {
    conversations: ConversationSummary[];
    contacts: Contact[];
    blocked: Contact[];
    search: string | null;
    active: number | null;
    messages: MessageView[];
    can_post?: boolean;
}

export default function MessagesIndex({ conversations, contacts, blocked, search, active, messages, can_post }: Props) {
    const t = useT();
    const current = conversations.find((conversation) => conversation.id === active) ?? null;

    return (
        <AppLayout title={t('messaging.title')} wide fastPoll={Boolean(active)}>
            <PageHeader title={t('messaging.title')} description={t('messaging.description')} />
            <div className="grid gap-6 lg:grid-cols-[320px_1fr]">
                <div className="flex flex-col gap-6">
                    <ConversationList conversations={conversations} active={active} />
                    <NewConversation contacts={contacts} search={search} />
                    {blocked.length > 0 ? <BlockedList blocked={blocked} /> : null}
                </div>
                {current ? (
                    <Thread conversation={current} messages={messages} canPost={can_post ?? false} />
                ) : (
                    <Card className="flex items-center justify-center">
                        <EmptyState
                            icon={<MessageSquare className="h-8 w-8" />}
                            title={t('messaging.pick')}
                            description={conversations.length === 0 ? t('messaging.no_conversations') : undefined}
                        />
                    </Card>
                )}
            </div>
        </AppLayout>
    );
}

function ConversationList({ conversations, active }: { conversations: ConversationSummary[]; active: number | null }) {
    const t = useT();

    return (
        <Card>
            <CardHeader className="pb-3">
                <CardTitle className="text-base">{t('messaging.conversations')}</CardTitle>
            </CardHeader>
            <CardContent className="p-2 pt-0">
                {conversations.length === 0 ? (
                    <p className="px-4 pb-4 text-sm text-muted-foreground">{t('messaging.no_conversations')}</p>
                ) : (
                    <ul aria-label={t('messaging.conversations')} className="flex flex-col gap-1">
                        {conversations.map((conversation) => (
                            <li key={conversation.id}>
                                <Link
                                    href={`/dashboard/messages/${conversation.id}`}
                                    aria-current={conversation.id === active ? 'page' : undefined}
                                    className={cn(
                                        'flex items-start gap-3 rounded-md px-3 py-2 text-sm hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none',
                                        conversation.id === active && 'bg-muted',
                                    )}
                                >
                                    {conversation.kind === 'group' ? (
                                        <Users
                                            className="mt-0.5 h-4 w-4 shrink-0 text-muted-foreground"
                                            aria-hidden="true"
                                        />
                                    ) : (
                                        <MessageSquare
                                            className="mt-0.5 h-4 w-4 shrink-0 text-muted-foreground"
                                            aria-hidden="true"
                                        />
                                    )}
                                    <span className="min-w-0 flex-1">
                                        <span className="block truncate font-medium">{conversation.title}</span>
                                        {conversation.last_message ? (
                                            <span className="block truncate text-xs text-muted-foreground">
                                                {conversation.last_message}
                                            </span>
                                        ) : null}
                                    </span>
                                    {conversation.unread > 0 ? (
                                        <Badge
                                            variant="gold"
                                            aria-label={t('messaging.unread', { count: conversation.unread })}
                                        >
                                            {conversation.unread}
                                        </Badge>
                                    ) : null}
                                </Link>
                            </li>
                        ))}
                    </ul>
                )}
            </CardContent>
        </Card>
    );
}

function NewConversation({ contacts, search }: { contacts: Contact[]; search: string | null }) {
    const t = useT();
    const [query, setQuery] = useState(search ?? '');
    const [chosen, setChosen] = useState<number[]>([]);

    function find(event: FormEvent) {
        event.preventDefault();
        router.get(window.location.pathname, query ? { search: query } : {}, {
            only: ['contacts', 'search'],
            preserveState: true,
            preserveScroll: true,
            replace: true,
        });
    }

    return (
        <Card>
            <CardHeader className="pb-3">
                <CardTitle className="text-base">{t('messaging.new')}</CardTitle>
            </CardHeader>
            <CardContent className="grid gap-4">
                <form onSubmit={find} role="search" className="flex gap-2">
                    <label htmlFor="contact-search" className="sr-only">
                        {t('messaging.search_contacts')}
                    </label>
                    <Input
                        id="contact-search"
                        type="search"
                        value={query}
                        onChange={(event) => setQuery(event.target.value)}
                        placeholder={t('messaging.search_contacts')}
                        maxLength={100}
                    />
                    <Button type="submit" variant="outline" size="icon" aria-label={t('messaging.search_contacts')}>
                        <Search className="h-4 w-4" aria-hidden="true" />
                    </Button>
                </form>
                <Form action="/dashboard/messages" method="post" className="grid gap-3">
                    {({ errors, processing }) => (
                        <>
                            {contacts.length === 0 ? (
                                <p className="text-sm text-muted-foreground">{t('messaging.no_contacts')}</p>
                            ) : (
                                <fieldset className="grid max-h-56 gap-2 overflow-y-auto">
                                    <legend className="mb-1 text-sm font-medium">{t('messaging.contacts')}</legend>
                                    {contacts.map((contact) => (
                                        <Checkbox
                                            key={contact.id}
                                            name="user_ids[]"
                                            value={contact.id}
                                            checked={chosen.includes(contact.id)}
                                            onChange={(event) =>
                                                setChosen((ids) =>
                                                    event.target.checked
                                                        ? [...ids, contact.id]
                                                        : ids.filter((id) => id !== contact.id),
                                                )
                                            }
                                            label={contact.name}
                                        />
                                    ))}
                                </fieldset>
                            )}
                            <InputError message={errors.user_ids} />
                            {chosen.length > 1 ? (
                                <Field
                                    label={t('messaging.group_name')}
                                    htmlFor="group-title"
                                    error={errors.title}
                                    hint={t('messaging.group_hint')}
                                >
                                    <Input id="group-title" name="title" maxLength={120} />
                                </Field>
                            ) : null}
                            <Button type="submit" disabled={processing || chosen.length === 0}>
                                {t('messaging.start')}
                            </Button>
                        </>
                    )}
                </Form>
            </CardContent>
        </Card>
    );
}

function Thread({
    conversation,
    messages,
    canPost,
}: {
    conversation: ConversationSummary;
    messages: MessageView[];
    canPost: boolean;
}) {
    const t = useT();
    const { realtime } = usePage<SharedProps>().props;
    const end = useRef<HTMLDivElement>(null);
    const [reporting, setReporting] = useState(false);
    const other = conversation.kind === 'direct' ? conversation.participants[0] : null;

    useEffect(() => {
        end.current?.scrollIntoView({ block: 'end' });
    }, [messages.length]);

    return (
        <Card className="flex min-h-[32rem] flex-col">
            <CardHeader className="flex-row flex-wrap items-center justify-between gap-2 border-b pb-4">
                <div className="min-w-0">
                    <CardTitle className="truncate" id="thread-title">
                        {conversation.title}
                    </CardTitle>
                    <p className="text-xs text-muted-foreground" aria-live="polite">
                        {realtime ? t('messaging.live') : t('messaging.polling')}
                    </p>
                </div>
                <div className="flex flex-wrap gap-2">
                    {other ? (
                        <Form action="/dashboard/message-blocks" method="post">
                            <input type="hidden" name="user_id" value={other.id} />
                            <Button type="submit" variant="outline" size="sm">
                                <ShieldOff className="h-4 w-4" aria-hidden="true" />{' '}
                                {t('messaging.block', { name: other.name })}
                            </Button>
                        </Form>
                    ) : (
                        <Form action={`/dashboard/messages/${conversation.id}`} method="delete">
                            <Button type="submit" variant="outline" size="sm">
                                <LogOut className="h-4 w-4" aria-hidden="true" /> {t('messaging.leave')}
                            </Button>
                        </Form>
                    )}
                    <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => setReporting((open) => !open)}
                        aria-expanded={reporting}
                    >
                        <Flag className="h-4 w-4" aria-hidden="true" /> {t('messaging.report')}
                    </Button>
                </div>
            </CardHeader>

            {reporting ? (
                <Form
                    action={`/dashboard/messages/${conversation.id}/reports`}
                    method="post"
                    onSuccess={() => setReporting(false)}
                    className="grid gap-3 border-b bg-muted/40 p-4"
                >
                    {({ errors, processing }) => (
                        <>
                            {other ? <input type="hidden" name="reported_user_id" value={other.id} /> : null}
                            <Field label={t('messaging.report_reason')} htmlFor="report-reason" error={errors.reason}>
                                <Textarea id="report-reason" name="reason" required maxLength={2000} />
                            </Field>
                            <div>
                                <Button type="submit" variant="destructive" size="sm" disabled={processing}>
                                    {t('messaging.report_submit')}
                                </Button>
                            </div>
                        </>
                    )}
                </Form>
            ) : null}

            <div
                className="flex-1 overflow-y-auto p-4"
                role="log"
                aria-labelledby="thread-title"
                aria-live="polite"
                tabIndex={0}
            >
                <ol className="flex flex-col gap-3">
                    {messages.map((message) => (
                        <li key={message.id} className={cn('flex', message.mine ? 'justify-end' : 'justify-start')}>
                            <div
                                className={cn(
                                    'max-w-[80%] rounded-lg px-3 py-2 text-sm',
                                    message.mine ? 'bg-navy text-navy-foreground' : 'border bg-card',
                                )}
                            >
                                <p
                                    className={cn(
                                        'text-xs font-medium',
                                        message.mine ? 'text-navy-foreground/70' : 'text-muted-foreground',
                                    )}
                                >
                                    {message.mine ? t('messaging.you') : message.sender.name} ·{' '}
                                    <time dateTime={message.created_at}>{formatDateTime(message.created_at)}</time>
                                </p>
                                <p className="mt-1 whitespace-pre-wrap">{message.body}</p>
                            </div>
                        </li>
                    ))}
                </ol>
                <div ref={end} />
            </div>

            <div className="border-t p-4">
                {canPost ? (
                    <Form
                        action={`/dashboard/messages/${conversation.id}/messages`}
                        method="post"
                        resetOnSuccess
                        options={{ preserveScroll: true }}
                        className="flex items-end gap-2"
                    >
                        {({ errors, processing }) => (
                            <>
                                <div className="flex-1">
                                    <label htmlFor="message-body" className="sr-only">
                                        {t('messaging.message')}
                                    </label>
                                    <Textarea
                                        id="message-body"
                                        name="body"
                                        required
                                        maxLength={5000}
                                        placeholder={t('messaging.message_placeholder')}
                                        className="min-h-16"
                                    />
                                    <InputError message={errors.body} />
                                </div>
                                <Button type="submit" disabled={processing}>
                                    {t('common.send')}
                                </Button>
                            </>
                        )}
                    </Form>
                ) : (
                    <p className="text-sm text-muted-foreground">{t('messaging.blocked_notice')}</p>
                )}
            </div>
        </Card>
    );
}

function BlockedList({ blocked }: { blocked: Contact[] }) {
    const t = useT();

    return (
        <Card>
            <CardHeader className="pb-3">
                <CardTitle className="text-base">{t('messaging.blocked')}</CardTitle>
            </CardHeader>
            <CardContent>
                <ul className="flex flex-col gap-2">
                    {blocked.map((person) => (
                        <li key={person.id} className="flex items-center justify-between gap-2 text-sm">
                            <span>{person.name}</span>
                            <Form action={`/dashboard/message-blocks/${person.id}`} method="delete">
                                <Button type="submit" variant="link" size="sm">
                                    {t('messaging.unblock')}
                                </Button>
                            </Form>
                        </li>
                    ))}
                </ul>
            </CardContent>
        </Card>
    );
}
