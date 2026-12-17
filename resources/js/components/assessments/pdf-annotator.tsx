import { useHttp } from '@inertiajs/react';
import { Check, Highlighter, MessageSquare, MousePointer2, PenLine, Stamp, Trash2 } from 'lucide-react';
import type { PDFDocumentLoadingTask, PDFDocumentProxy, RenderTask } from 'pdfjs-dist';
import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from 'react';

import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';

import type { AnnotationItem } from './types';

type Tool = 'select' | 'comment' | 'highlight' | 'stamp' | 'draw';
type StampKind = 'tick' | 'cross' | 'question' | 'star';

const stampGlyph: Record<StampKind, string> = { tick: '✓', cross: '✗', question: '?', star: '★' };

/** Starts loading a PDF lazily so pdf.js only ships to pages that show PDFs. */
async function startPdfLoad(url: string): Promise<PDFDocumentLoadingTask> {
    const [pdfjs, worker] = await Promise.all([
        import('pdfjs-dist'),
        import('pdfjs-dist/build/pdf.worker.min.mjs?url'),
    ]);
    pdfjs.GlobalWorkerOptions.workerSrc = worker.default;
    return pdfjs.getDocument({ url, withCredentials: true });
}

interface PdfLoadCallbacks {
    onLoad: (doc: PDFDocumentProxy) => void;
    onError: () => void;
}

/**
 * Coordinates a pdf.js loading task with React effect cleanup so the `PDFDocumentLoadingTask` is
 * always destroyed on unmount (pdfjs-dist v6 removed `.destroy()` from `PDFDocumentProxy`).
 */
export function mountPdfDocument(
    start: () => Promise<PDFDocumentLoadingTask>,
    { onLoad, onError }: PdfLoadCallbacks,
): () => void {
    let active = true;
    let loadingTask: PDFDocumentLoadingTask | null = null;

    const destroy = (task: PDFDocumentLoadingTask | null) => {
        void task?.destroy().catch(() => {});
    };

    start()
        .then((task) => {
            if (!active) {
                destroy(task);
                return null;
            }
            loadingTask = task;
            return task.promise;
        })
        .then((pdf) => {
            if (!pdf) return;
            if (active) onLoad(pdf);
            else destroy(pdf.loadingTask);
        })
        .catch(() => {
            if (active) onError();
        });

    return () => {
        active = false;
        destroy(loadingTask);
    };
}

function uid() {
    return Math.random().toString(36).slice(2, 10);
}

/**
 * Renders a submitted PDF page by page with an annotation layer. Editable for markers (saves each
 * page as JSON); read-only for learners reviewing released feedback.
 */
export function PdfAnnotator({
    fileUrl,
    saveUrl,
    initial,
    editable,
}: {
    fileUrl: string;
    saveUrl?: string;
    initial: Record<string, AnnotationItem[]>;
    editable: boolean;
}) {
    const [loaded, setLoaded] = useState<{ url: string; doc: PDFDocumentProxy } | null>(null);
    const [error, setError] = useState<{ url: string; message: string } | null>(null);
    const [pages, setPages] = useState<Record<string, AnnotationItem[]>>(initial);
    const [tool, setTool] = useState<Tool>(editable ? 'comment' : 'select');
    const [stamp, setStamp] = useState<StampKind>('tick');
    const [savedPage, setSavedPage] = useState<number | null>(null);

    useEffect(() => {
        return mountPdfDocument(() => startPdfLoad(fileUrl), {
            onLoad: (pdf) => {
                setError(null);
                setLoaded({ url: fileUrl, doc: pdf });
            },
            onError: () => {
                setLoaded(null);
                setError({ url: fileUrl, message: 'This PDF could not be displayed. Download it instead.' });
            },
        });
    }, [fileUrl]);

    const doc = loaded?.url === fileUrl ? loaded.doc : null;
    const activeError = error?.url === fileUrl ? error.message : null;

    const http = useHttp<{ page: number; items: AnnotationItem[] }>('put', saveUrl ?? '', { page: 1, items: [] });
    const saveQueue = useRef<Promise<void>>(Promise.resolve());

    function updatePage(page: number, items: AnnotationItem[]) {
        setPages((current) => ({ ...current, [page]: items }));
        if (!editable || !saveUrl) return;
        const payload = { page, items };
        saveQueue.current = saveQueue.current.then(async () => {
            http.transform(() => payload);
            try {
                await http.put(saveUrl);
                setSavedPage(page);
            } catch {
                // Keep queued saves flowing if a transient or aborted save fails.
            }
        });
    }

    if (activeError) return <p className="text-sm text-destructive">{activeError}</p>;
    if (!doc) return <p className="text-sm text-muted-foreground">Loading PDF…</p>;

    return (
        <div className="grid gap-3">
            {editable ? (
                <div
                    role="toolbar"
                    aria-label="Annotation tools"
                    className="sticky top-0 z-10 flex flex-wrap items-center gap-1 rounded-md border bg-card p-1"
                >
                    <ToolButton label="Select" active={tool === 'select'} onClick={() => setTool('select')}>
                        <MousePointer2 className="h-4 w-4" />
                    </ToolButton>
                    <ToolButton label="Comment" active={tool === 'comment'} onClick={() => setTool('comment')}>
                        <MessageSquare className="h-4 w-4" />
                    </ToolButton>
                    <ToolButton label="Highlight" active={tool === 'highlight'} onClick={() => setTool('highlight')}>
                        <Highlighter className="h-4 w-4" />
                    </ToolButton>
                    <ToolButton label="Draw" active={tool === 'draw'} onClick={() => setTool('draw')}>
                        <PenLine className="h-4 w-4" />
                    </ToolButton>
                    <ToolButton label="Stamp" active={tool === 'stamp'} onClick={() => setTool('stamp')}>
                        <Stamp className="h-4 w-4" />
                    </ToolButton>
                    {tool === 'stamp' ? (
                        <span className="ml-1 flex gap-1" aria-label="Stamp type">
                            {(Object.keys(stampGlyph) as StampKind[]).map((kind) => (
                                <button
                                    key={kind}
                                    type="button"
                                    aria-pressed={stamp === kind}
                                    aria-label={`${kind} stamp`}
                                    onClick={() => setStamp(kind)}
                                    className={cn(
                                        'h-8 w-8 rounded text-base focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none',
                                        stamp === kind ? 'bg-accent ring-1 ring-gold' : 'hover:bg-muted',
                                    )}
                                >
                                    {stampGlyph[kind]}
                                </button>
                            ))}
                        </span>
                    ) : null}
                    {savedPage !== null ? (
                        <span
                            className="ml-auto inline-flex items-center gap-1 px-2 text-xs text-muted-foreground"
                            aria-live="polite"
                        >
                            <Check className="h-3.5 w-3.5" /> Saved page {savedPage}
                        </span>
                    ) : null}
                </div>
            ) : null}
            {Array.from({ length: doc.numPages }, (_, i) => (
                <PdfPageView
                    key={i}
                    doc={doc}
                    number={i + 1}
                    items={pages[i + 1] ?? []}
                    tool={editable ? tool : 'select'}
                    stamp={stamp}
                    editable={editable}
                    onChange={(items) => updatePage(i + 1, items)}
                />
            ))}
        </div>
    );
}

function ToolButton({
    label,
    active,
    onClick,
    children,
}: {
    label: string;
    active: boolean;
    onClick: () => void;
    children: React.ReactNode;
}) {
    return (
        <Button
            variant={active ? 'default' : 'ghost'}
            size="sm"
            aria-pressed={active}
            onClick={onClick}
            className="gap-1"
        >
            {children}
            <span>{label}</span>
        </Button>
    );
}

function PdfPageView({
    doc,
    number,
    items,
    tool,
    stamp,
    editable,
    onChange,
}: {
    doc: PDFDocumentProxy;
    number: number;
    items: AnnotationItem[];
    tool: Tool;
    stamp: StampKind;
    editable: boolean;
    onChange: (items: AnnotationItem[]) => void;
}) {
    const canvas = useRef<HTMLCanvasElement>(null);
    const layer = useRef<HTMLDivElement>(null);
    const [size, setSize] = useState<{ width: number; height: number } | null>(null);
    const [draft, setDraft] = useState<AnnotationItem | null>(null);
    const [editing, setEditing] = useState<string | null>(null);
    const start = useRef<[number, number] | null>(null);

    useEffect(() => {
        let cancelled = false;
        let task: RenderTask | null = null;
        void doc
            .getPage(number)
            .then((page) => {
                if (cancelled || !canvas.current) return;
                const viewport = page.getViewport({ scale: 1.4 });
                const ratio = window.devicePixelRatio || 1;
                const target = canvas.current;
                target.width = Math.floor(viewport.width * ratio);
                target.height = Math.floor(viewport.height * ratio);
                target.style.width = `${viewport.width}px`;
                target.style.height = `${viewport.height}px`;
                setSize({ width: viewport.width, height: viewport.height });
                const render = page.render({
                    canvas: target,
                    viewport,
                    transform: ratio !== 1 ? [ratio, 0, 0, ratio, 0, 0] : undefined,
                });
                task = render;
                return render.promise;
            })
            .catch(() => {});
        return () => {
            cancelled = true;
            task?.cancel();
        };
    }, [doc, number]);

    function point(event: ReactPointerEvent): [number, number] {
        const rect = layer.current!.getBoundingClientRect();
        return [
            Math.min(1, Math.max(0, (event.clientX - rect.left) / rect.width)),
            Math.min(1, Math.max(0, (event.clientY - rect.top) / rect.height)),
        ];
    }

    function down(event: ReactPointerEvent) {
        if (!editable || tool === 'select') return;
        const [x, y] = point(event);
        if (tool === 'comment') {
            const id = uid();
            onChange([...items, { id, type: 'comment', x, y, text: '' }]);
            setEditing(id);
            return;
        }
        if (tool === 'stamp') {
            onChange([...items, { id: uid(), type: 'stamp', x, y, stamp }]);
            return;
        }
        layer.current?.setPointerCapture(event.pointerId);
        start.current = [x, y];
        setDraft(
            tool === 'highlight'
                ? { id: uid(), type: 'highlight', x, y, w: 0, h: 0 }
                : { id: uid(), type: 'draw', points: [[x, y]] },
        );
    }

    function move(event: ReactPointerEvent) {
        if (!draft || !start.current) return;
        const [x, y] = point(event);
        if (draft.type === 'highlight') {
            const [sx, sy] = start.current;
            setDraft({ ...draft, x: Math.min(sx, x), y: Math.min(sy, y), w: Math.abs(x - sx), h: Math.abs(y - sy) });
        } else if (draft.type === 'draw') {
            setDraft({ ...draft, points: [...draft.points, [x, y]] });
        }
    }

    function up() {
        if (draft && (draft.type !== 'highlight' || (draft.w > 0.005 && draft.h > 0.003))) {
            onChange([...items, draft]);
        }
        setDraft(null);
        start.current = null;
    }

    const comments = items.filter((item) => item.type === 'comment');
    const shown = draft ? [...items, draft] : items;

    return (
        <figure className="grid gap-2">
            <div className="relative mx-auto w-fit max-w-full overflow-auto rounded-md border bg-white shadow-sm">
                <canvas ref={canvas} aria-label={`Page ${number}`} />
                {size ? (
                    <div
                        ref={layer}
                        data-testid={`annotation-layer-${number}`}
                        className={cn('absolute inset-0', editable && tool !== 'select' ? 'cursor-crosshair' : '')}
                        onPointerDown={down}
                        onPointerMove={move}
                        onPointerUp={up}
                    >
                        <svg
                            className="pointer-events-none absolute inset-0 h-full w-full"
                            viewBox="0 0 1 1"
                            preserveAspectRatio="none"
                        >
                            {shown.map((item) =>
                                item.type === 'highlight' ? (
                                    <rect
                                        key={item.id}
                                        x={item.x}
                                        y={item.y}
                                        width={item.w}
                                        height={item.h}
                                        fill="rgba(212,175,55,0.35)"
                                    />
                                ) : item.type === 'draw' ? (
                                    <polyline
                                        key={item.id}
                                        points={item.points.map(([x, y]) => `${x},${y}`).join(' ')}
                                        fill="none"
                                        stroke="#cc1c1c"
                                        strokeWidth={2}
                                        vectorEffect="non-scaling-stroke"
                                    />
                                ) : null,
                            )}
                        </svg>
                        {shown.map((item) =>
                            item.type === 'stamp' ? (
                                <span
                                    key={item.id}
                                    className="pointer-events-none absolute -translate-y-1/2 text-2xl font-bold text-destructive"
                                    style={{ left: `${item.x * 100}%`, top: `${item.y * 100}%` }}
                                    aria-label={`${item.stamp} stamp`}
                                >
                                    {stampGlyph[item.stamp]}
                                </span>
                            ) : item.type === 'comment' ? (
                                <button
                                    key={item.id}
                                    type="button"
                                    onPointerDown={(e) => e.stopPropagation()}
                                    onClick={() => setEditing(editing === item.id ? null : item.id)}
                                    className="absolute flex h-6 min-w-6 -translate-x-1/2 -translate-y-1/2 items-center justify-center rounded-full bg-gold px-1 text-xs font-bold text-navy shadow focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
                                    style={{ left: `${item.x * 100}%`, top: `${item.y * 100}%` }}
                                    aria-label={`Comment ${comments.indexOf(item) + 1}`}
                                >
                                    {comments.indexOf(item) + 1}
                                </button>
                            ) : null,
                        )}
                    </div>
                ) : null}
            </div>
            {comments.length || items.length ? (
                <figcaption className="mx-auto grid w-full max-w-2xl gap-2">
                    {comments.map((comment, index) =>
                        comment.type === 'comment' ? (
                            <div key={comment.id} className="flex items-start gap-2 text-sm">
                                <span className="mt-1.5 flex h-5 min-w-5 items-center justify-center rounded-full bg-gold px-1 text-xs font-bold text-navy">
                                    {index + 1}
                                </span>
                                {editable ? (
                                    <textarea
                                        aria-label={`Comment ${index + 1} on page ${number}`}
                                        autoFocus={editing === comment.id}
                                        defaultValue={comment.text}
                                        onBlur={(e) =>
                                            e.target.value !== comment.text &&
                                            onChange(
                                                items.map((item) =>
                                                    item.id === comment.id
                                                        ? { ...comment, text: e.target.value }
                                                        : item,
                                                ),
                                            )
                                        }
                                        className="min-h-12 flex-1 rounded-md border border-input bg-card px-2 py-1 text-sm focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
                                    />
                                ) : (
                                    <p className="flex-1 pt-1 whitespace-pre-wrap">{comment.text}</p>
                                )}
                            </div>
                        ) : null,
                    )}
                    {editable && items.length ? (
                        <div className="flex gap-2">
                            <Button variant="ghost" size="sm" onClick={() => onChange(items.slice(0, -1))}>
                                Undo last on page {number}
                            </Button>
                            <Button variant="ghost" size="sm" onClick={() => onChange([])}>
                                <Trash2 className="h-4 w-4" /> Clear page {number}
                            </Button>
                        </div>
                    ) : null}
                </figcaption>
            ) : null}
        </figure>
    );
}
