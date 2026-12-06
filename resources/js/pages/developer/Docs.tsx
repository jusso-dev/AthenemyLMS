import { Link } from '@inertiajs/react';
import { ArrowLeft, Download } from 'lucide-react';

import { Badge } from '@/components/ui/badge';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

interface Parameter {
    name: string;
    in: string;
    required?: boolean;
    description?: string;
    schema?: { type?: string | string[]; enum?: string[] };
}

interface Operation {
    tags?: string[];
    operationId: string;
    summary: string;
    security?: Record<string, string[]>[];
    parameters?: Parameter[];
    requestBody?: { content: Record<string, { schema: { $ref?: string } }> };
    responses: Record<string, { description: string }>;
}

interface Spec {
    info: { title: string; version: string; description: string };
    servers: { url: string }[];
    paths: Record<string, Record<string, Operation>>;
    components: { schemas: Record<string, unknown> };
    'x-scopes': Record<string, string>;
    'x-event-types': string[];
}

const methodColours: Record<string, string> = {
    get: 'bg-emerald-100 text-emerald-900 dark:bg-emerald-950 dark:text-emerald-200',
    post: 'bg-sky-100 text-sky-900 dark:bg-sky-950 dark:text-sky-200',
    put: 'bg-amber-100 text-amber-900 dark:bg-amber-950 dark:text-amber-200',
    delete: 'bg-red-100 text-red-900 dark:bg-red-950 dark:text-red-200',
};

const nodeVerify = `import { createHmac, timingSafeEqual } from 'node:crypto';

export function verify(secret, header, rawBody, toleranceSeconds = 300) {
  const parts = Object.fromEntries(header.split(',').map((p) => p.split('=')));
  const t = Number(parts.t);
  if (!t || Math.abs(Date.now() / 1000 - t) > toleranceSeconds) return false;
  const expected = createHmac('sha256', secret).update(\`\${t}.\${rawBody}\`).digest();
  const given = Buffer.from(parts.v1 ?? '', 'hex');
  return given.length === expected.length && timingSafeEqual(given, expected);
}`;

const pythonVerify = `import hashlib, hmac, time

def verify(secret: str, header: str, raw_body: bytes, tolerance: int = 300) -> bool:
    parts = dict(p.split("=", 1) for p in header.split(","))
    t = int(parts.get("t", "0"))
    if not t or abs(time.time() - t) > tolerance:
        return False
    expected = hmac.new(secret.encode(), f"{t}.".encode() + raw_body, hashlib.sha256).hexdigest()
    return hmac.compare_digest(expected, parts.get("v1", ""))`;

const sdkQuickstart = `import { Athenemy } from '@athenemy/sdk';

const athenemy = new Athenemy({ apiKey: process.env.ATHENEMY_API_KEY!, baseUrl: '<base url>' });

const me = await athenemy.me.get();
for await (const course of athenemy.courses.list()) console.log(course.title);
await athenemy.enrollments.create({ course_id: 42, email: 'learner@example.com' });`;

function Code({ children, label }: { children: string; label: string }) {
    return (
        <pre
            aria-label={label}
            className="overflow-x-auto rounded-md bg-navy p-4 font-mono text-xs leading-relaxed text-white"
        >
            <code>{children}</code>
        </pre>
    );
}

export default function DeveloperDocs({ spec }: { spec: Spec }) {
    const base = spec.servers[0]?.url ?? '/api/v1';
    const groups = new Map<string, { path: string; method: string; operation: Operation }[]>();
    for (const [path, methods] of Object.entries(spec.paths)) {
        for (const [method, operation] of Object.entries(methods)) {
            const tag = operation.tags?.[0] ?? 'Other';
            groups.set(tag, [...(groups.get(tag) ?? []), { path, method, operation }]);
        }
    }

    return (
        <AppLayout title="API reference">
            <Link
                href="/dashboard/developer"
                className="mb-4 inline-flex items-center gap-1 text-sm text-primary hover:underline"
            >
                <ArrowLeft className="h-4 w-4" aria-hidden="true" /> Developer platform
            </Link>
            <PageHeader
                eyebrow={`OpenAPI ${spec.info.version}`}
                title={spec.info.title}
                description={spec.info.description}
                actions={
                    <a
                        href="/api/v1/openapi.json"
                        className="inline-flex items-center gap-2 text-sm font-medium text-primary hover:underline"
                        download
                    >
                        <Download className="h-4 w-4" aria-hidden="true" /> openapi.json
                    </a>
                }
            />

            <div className="grid gap-6 lg:grid-cols-[220px_1fr]">
                <nav aria-label="API sections" className="hidden lg:block">
                    <ul className="sticky top-6 space-y-1 text-sm">
                        <li>
                            <a href="#quickstart" className="text-primary hover:underline">
                                Quickstart
                            </a>
                        </li>
                        {[...groups.keys()].map((tag) => (
                            <li key={tag}>
                                <a href={`#tag-${tag}`} className="text-primary hover:underline">
                                    {tag}
                                </a>
                            </li>
                        ))}
                        <li>
                            <a href="#webhooks" className="text-primary hover:underline">
                                Webhook signatures
                            </a>
                        </li>
                    </ul>
                </nav>

                <div className="min-w-0 space-y-8">
                    <Card id="quickstart">
                        <CardHeader>
                            <CardTitle>Quickstart</CardTitle>
                        </CardHeader>
                        <CardContent className="space-y-4 text-sm">
                            <p>
                                Create a key on the developer page, then send it as a Bearer token. Base URL:{' '}
                                <code className="font-mono">{base}</code>
                            </p>
                            <Code label="curl example">{`curl -H "Authorization: Bearer ath_live_…" ${base}/me`}</Code>
                            <p>
                                TypeScript SDK (<code className="font-mono">sdk/typescript</code> in the repository),
                                plus a Bruno collection in <code className="font-mono">sdk/collections</code> and
                                runnable examples in <code className="font-mono">sdk/examples</code>:
                            </p>
                            <Code label="SDK quickstart">{sdkQuickstart.replace('<base url>', base)}</Code>
                            <div>
                                <h3 className="mb-2 font-semibold">Scopes</h3>
                                <ul className="grid gap-1 sm:grid-cols-2">
                                    {Object.entries(spec['x-scopes']).map(([scope, description]) => (
                                        <li key={scope}>
                                            <code className="font-mono text-xs">{scope}</code> —{' '}
                                            <span className="text-muted-foreground">{description}</span>
                                        </li>
                                    ))}
                                </ul>
                            </div>
                        </CardContent>
                    </Card>

                    {[...groups.entries()].map(([tag, operations]) => (
                        <section key={tag} id={`tag-${tag}`} aria-labelledby={`heading-${tag}`} className="space-y-3">
                            <h2 id={`heading-${tag}`} className="text-lg font-semibold">
                                {tag}
                            </h2>
                            {operations.map(({ path, method, operation }) => {
                                const scopes = operation.security?.flatMap((entry) => entry.bearerAuth ?? []) ?? [];
                                const body = operation.requestBody?.content['application/json']?.schema.$ref
                                    ?.split('/')
                                    .pop();
                                return (
                                    <Card key={`${method}-${path}`}>
                                        <CardContent className="space-y-3 pt-5 text-sm">
                                            <div className="flex flex-wrap items-center gap-2">
                                                <span
                                                    className={`rounded px-2 py-0.5 font-mono text-xs font-semibold uppercase ${methodColours[method] ?? ''}`}
                                                >
                                                    {method}
                                                </span>
                                                <code className="font-mono">{path}</code>
                                                {scopes.map((scope) => (
                                                    <Badge key={scope} variant="outline">
                                                        {scope}
                                                    </Badge>
                                                ))}
                                            </div>
                                            <p>{operation.summary}</p>
                                            {operation.parameters?.length ? (
                                                <ul className="space-y-1 text-xs">
                                                    {operation.parameters.map((parameter) => (
                                                        <li key={`${parameter.in}-${parameter.name}`}>
                                                            <code className="font-mono">{parameter.name}</code>{' '}
                                                            <span className="text-muted-foreground">
                                                                ({parameter.in}
                                                                {parameter.required ? ', required' : ''}
                                                                {parameter.schema?.enum
                                                                    ? `: ${parameter.schema.enum.join(' | ')}`
                                                                    : ''}
                                                                )
                                                                {parameter.description
                                                                    ? ` — ${parameter.description}`
                                                                    : ''}
                                                            </span>
                                                        </li>
                                                    ))}
                                                </ul>
                                            ) : null}
                                            {body ? (
                                                <details>
                                                    <summary className="cursor-pointer text-xs text-primary">
                                                        Request body: {body}
                                                    </summary>
                                                    <Code label={`${body} schema`}>
                                                        {JSON.stringify(spec.components.schemas[body], null, 2)}
                                                    </Code>
                                                </details>
                                            ) : null}
                                            <p className="text-xs text-muted-foreground">
                                                Responses: {Object.keys(operation.responses).join(', ')}
                                            </p>
                                        </CardContent>
                                    </Card>
                                );
                            })}
                        </section>
                    ))}

                    <Card id="webhooks">
                        <CardHeader>
                            <CardTitle>Webhook signatures</CardTitle>
                        </CardHeader>
                        <CardContent className="space-y-4 text-sm">
                            <p>
                                Each delivery is a JSON <code className="font-mono">POST</code> with{' '}
                                <code className="font-mono">Athenemy-Event</code>,{' '}
                                <code className="font-mono">Athenemy-Delivery</code>, and{' '}
                                <code className="font-mono">Athenemy-Signature: t=&lt;unix&gt;,v1=&lt;hex&gt;</code>.
                                The signature is HMAC-SHA256 of{' '}
                                <code className="font-mono">&lt;t&gt;.&lt;raw body&gt;</code> using your endpoint's
                                signing secret. Verify against the raw body, compare in constant time, and reject
                                timestamps older than five minutes. Respond with any 2xx within 15 seconds; other
                                responses retry with exponential backoff for up to 8 attempts.
                            </p>
                            <p>
                                Events:{' '}
                                {spec['x-event-types'].map((event) => (
                                    <code key={event} className="mr-2 font-mono text-xs">
                                        {event}
                                    </code>
                                ))}
                            </p>
                            <h3 className="font-semibold">Node.js</h3>
                            <Code label="Node.js verification">{nodeVerify}</Code>
                            <h3 className="font-semibold">Python</h3>
                            <Code label="Python verification">{pythonVerify}</Code>
                        </CardContent>
                    </Card>
                </div>
            </div>
        </AppLayout>
    );
}
