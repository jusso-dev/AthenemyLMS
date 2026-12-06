import {
    BookOpen,
    ClipboardCheck,
    FileText,
    Link2,
    MessagesSquare,
    Package,
    Plug,
    Puzzle,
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
};

/** Renders the lucide icon a registered activity kind names, with a neutral fallback for new kinds. */
export function ActivityIcon({ name, className }: { name: string; className?: string }) {
    const Icon = icons[name] ?? Puzzle;
    return <Icon className={className} aria-hidden="true" />;
}
