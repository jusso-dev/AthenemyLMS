import { useMemo } from 'react';

import { cn } from '@/lib/utils';

/**
 * Renders a safe subset of Markdown. Every character of the source is HTML-escaped before any
 * formatting is applied, and links only keep http(s), mailto, or relative targets, so lesson
 * authors can't inject markup or script URLs into the preview.
 */
export function renderMarkdown(source: string): string {
    const lines = source.replace(/\r\n?/g, '\n').split('\n');
    const html: string[] = [];
    let paragraph: string[] = [];
    let list: { tag: 'ul' | 'ol'; items: string[] } | null = null;
    let code: string[] | null = null;

    const flushParagraph = () => {
        if (paragraph.length) html.push(`<p>${inline(paragraph.join(' '))}</p>`);
        paragraph = [];
    };
    const flushList = () => {
        if (list)
            html.push(`<${list.tag}>${list.items.map((item) => `<li>${inline(item)}</li>`).join('')}</${list.tag}>`);
        list = null;
    };

    for (const line of lines) {
        if (code) {
            if (line.trim().startsWith('```')) {
                html.push(`<pre><code>${escape(code.join('\n'))}</code></pre>`);
                code = null;
            } else {
                code.push(line);
            }
            continue;
        }

        const trimmed = line.trim();
        if (trimmed.startsWith('```')) {
            flushParagraph();
            flushList();
            code = [];
            continue;
        }
        if (trimmed === '') {
            flushParagraph();
            flushList();
            continue;
        }

        const heading = /^(#{1,4})\s+(.*)$/.exec(trimmed);
        if (heading) {
            flushParagraph();
            flushList();
            const level = heading[1].length + 1;
            html.push(`<h${level}>${inline(heading[2])}</h${level}>`);
            continue;
        }
        if (/^(-{3,}|\*{3,})$/.test(trimmed)) {
            flushParagraph();
            flushList();
            html.push('<hr />');
            continue;
        }
        if (trimmed.startsWith('>')) {
            flushParagraph();
            flushList();
            html.push(`<blockquote>${inline(trimmed.replace(/^>\s?/, ''))}</blockquote>`);
            continue;
        }

        const bullet = /^[-*+]\s+(.*)$/.exec(trimmed);
        const ordered = /^\d+[.)]\s+(.*)$/.exec(trimmed);
        if (bullet || ordered) {
            flushParagraph();
            const tag = bullet ? 'ul' : 'ol';
            if (list && list.tag !== tag) flushList();
            list ??= { tag, items: [] };
            list.items.push((bullet ?? ordered)![1]);
            continue;
        }

        flushList();
        paragraph.push(trimmed);
    }

    if (code) html.push(`<pre><code>${escape(code.join('\n'))}</code></pre>`);
    flushParagraph();
    flushList();

    return html.join('\n');
}

function inline(text: string): string {
    const codeSpans: string[] = [];
    let out = escape(text).replace(/`([^`]+)`/g, (_, body: string) => {
        codeSpans.push(`<code>${body}</code>`);
        return `\uE000${codeSpans.length - 1}\uE001`;
    });

    out = out
        .replace(/!\[([^\]]*)\]\(([^)\s]+)\)/g, (_, alt: string, url: string) =>
            safeUrl(url) ? `<img src="${url}" alt="${alt}" loading="lazy" />` : alt,
        )
        .replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, (_, label: string, url: string) =>
            safeUrl(url) ? `<a href="${url}" target="_blank" rel="noopener noreferrer nofollow">${label}</a>` : label,
        )
        .replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>')
        .replace(/(^|[^*])\*([^*]+)\*/g, '$1<em>$2</em>')
        .replace(/~~([^~]+)~~/g, '<del>$1</del>');

    return out.replace(/\uE000(\d+)\uE001/g, (match, index: string) => codeSpans[Number(index)] ?? match);
}

function safeUrl(url: string): boolean {
    const decoded = url.replace(/&amp;/g, '&');
    return /^(https?:\/\/|mailto:|\/(?!\/)|#)/i.test(decoded);
}

function escape(text: string): string {
    return text
        .replace(/&/g, '&amp;')
        .replace(/</g, '&lt;')
        .replace(/>/g, '&gt;')
        .replace(/"/g, '&quot;')
        .replace(/'/g, '&#39;');
}

export function Markdown({ source, className }: { source: string; className?: string }) {
    const html = useMemo(() => renderMarkdown(source), [source]);

    if (!source.trim()) {
        return <p className={cn('text-sm text-muted-foreground italic', className)}>Nothing to preview yet.</p>;
    }

    return <div className={cn('prose-lesson', className)} dangerouslySetInnerHTML={{ __html: html }} />;
}
