import {
    BookA,
    BookOpen,
    ClipboardCheck,
    Database,
    FileText,
    Link2,
    ListChecks,
    MessageSquareText,
    MessagesSquare,
    NotebookPen,
    Package,
    Plug,
    Puzzle,
    Sparkles,
    UsersRound,
    Video,
    type LucideIcon,
} from 'lucide-react';

const icons: Record<string, LucideIcon> = {
    'book-open': BookOpen,
    'file-text': FileText,
    link: Link2,
    'clipboard-check': ClipboardCheck,
    package: Package,
    plug: Plug,
    video: Video,
    'messages-square': MessagesSquare,
    'users-round': UsersRound,
    'book-a': BookA,
    'notebook-pen': NotebookPen,
    'list-checks': ListChecks,
    'message-square-text': MessageSquareText,
    database: Database,
    sparkles: Sparkles,
};

/** Renders the lucide icon a registered activity kind names, with a neutral fallback for new kinds. */
export function ActivityIcon({ name, className }: { name: string; className?: string }) {
    const Icon = icons[name] ?? Puzzle;
    return <Icon className={className} aria-hidden="true" />;
}
