import type { PDFDocumentLoadingTask, PDFDocumentProxy } from 'pdfjs-dist';
import { describe, expect, it, vi } from 'vite-plus/test';

import { mountPdfDocument } from './pdf-annotator';

/** Minimal one-page PDF matching the inline test fixture used in E2E grading tests. */
function minimalPdfBytes(): Uint8Array {
    const stream = 'BT /F1 18 Tf 72 700 Td (Hello PDF) Tj ET';
    const objects = [
        '<</Type/Catalog/Pages 2 0 R>>',
        '<</Type/Pages/Kids[3 0 R]/Count 1/MediaBox[0 0 612 792]>>',
        '<</Type/Page/Parent 2 0 R/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>>>',
        `<</Length ${stream.length}>>stream\n${stream}\nendstream`,
        '<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>',
    ];
    let body = '%PDF-1.4\n';
    const offsets: number[] = [];
    objects.forEach((object, index) => {
        offsets.push(body.length);
        body += `${index + 1} 0 obj${object}endobj\n`;
    });
    const xref = body.length;
    body += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
    body += offsets.map((offset) => `${String(offset).padStart(10, '0')} 00000 n \n`).join('');
    body += `trailer<</Size ${objects.length + 1}/Root 1 0 R>>\nstartxref\n${xref}\n%%EOF\n`;
    return new TextEncoder().encode(body);
}

function fakeLoadingTask(promise: Promise<PDFDocumentProxy>) {
    const destroy = vi.fn(() => Promise.resolve());
    const task = { promise, destroy } as unknown as PDFDocumentLoadingTask;
    return { task, destroy };
}

function fakeDoc(loadingTask: PDFDocumentLoadingTask): PDFDocumentProxy {
    // Intentionally omits `.destroy` to mirror pdfjs-dist v6 `PDFDocumentProxy`.
    return { numPages: 1, loadingTask } as unknown as PDFDocumentProxy;
}

async function flushMicrotasks() {
    await new Promise((resolve) => setTimeout(resolve, 0));
}

describe('mountPdfDocument', () => {
    it('destroys the loadingTask on cleanup after the document loads', async () => {
        let resolveDoc!: (doc: PDFDocumentProxy) => void;
        const promise = new Promise<PDFDocumentProxy>((resolve) => {
            resolveDoc = resolve;
        });
        const { task, destroy } = fakeLoadingTask(promise);
        const doc = fakeDoc(task);

        const onLoad = vi.fn();
        const onError = vi.fn();

        const cleanup = mountPdfDocument(() => Promise.resolve(task), { onLoad, onError });
        resolveDoc(doc);
        await flushMicrotasks();

        expect(onLoad).toHaveBeenCalledExactlyOnceWith(doc);
        expect(onError).not.toHaveBeenCalled();

        expect(() => cleanup()).not.toThrow();
        expect(destroy).toHaveBeenCalledTimes(1);
    });

    it('destroys the loadingTask if unmounted before the dynamic loader resolves', async () => {
        let resolveStart!: (task: PDFDocumentLoadingTask) => void;
        const startPromise = new Promise<PDFDocumentLoadingTask>((resolve) => {
            resolveStart = resolve;
        });
        const { task, destroy } = fakeLoadingTask(Promise.resolve(fakeDoc({} as PDFDocumentLoadingTask)));

        const onLoad = vi.fn();
        const onError = vi.fn();

        const cleanup = mountPdfDocument(() => startPromise, { onLoad, onError });
        cleanup();
        resolveStart(task);
        await flushMicrotasks();

        expect(destroy).toHaveBeenCalledTimes(1);
        expect(onLoad).not.toHaveBeenCalled();
        expect(onError).not.toHaveBeenCalled();
    });

    it('destroys the loadingTask and ignores errors when unmounted mid-load', async () => {
        let rejectDoc!: (reason?: unknown) => void;
        const promise = new Promise<PDFDocumentProxy>((_, reject) => {
            rejectDoc = reject;
        });
        const { task, destroy } = fakeLoadingTask(promise);

        const onLoad = vi.fn();
        const onError = vi.fn();

        const cleanup = mountPdfDocument(() => Promise.resolve(task), { onLoad, onError });
        await flushMicrotasks();

        cleanup();
        rejectDoc(new Error('Aborted'));
        await flushMicrotasks();

        expect(destroy).toHaveBeenCalledTimes(1);
        expect(onLoad).not.toHaveBeenCalled();
        expect(onError).not.toHaveBeenCalled();
    });

    it('calls onError when loading fails while mounted', async () => {
        const { task } = fakeLoadingTask(Promise.reject(new Error('404')));
        const onLoad = vi.fn();
        const onError = vi.fn();

        mountPdfDocument(() => Promise.resolve(task), { onLoad, onError });
        await flushMicrotasks();

        expect(onLoad).not.toHaveBeenCalled();
        expect(onError).toHaveBeenCalledTimes(1);
    });

    it('loads and cleanly destroys a real pdfjs-dist v6 document without calling doc.destroy', async () => {
        const pdfjs = await import('pdfjs-dist/legacy/build/pdf.mjs');
        let loadedDoc: PDFDocumentProxy | null = null;
        let errored = false;

        const cleanup = mountPdfDocument(() => Promise.resolve(pdfjs.getDocument({ data: minimalPdfBytes() })), {
            onLoad: (doc) => {
                loadedDoc = doc;
            },
            onError: () => {
                errored = true;
            },
        });

        await vi.waitFor(() => {
            expect(loadedDoc).not.toBeNull();
        });

        expect(errored).toBe(false);
        expect(loadedDoc!.numPages).toBe(1);
        expect('destroy' in loadedDoc!).toBe(false);
        expect(() => cleanup()).not.toThrow();
    });
});
