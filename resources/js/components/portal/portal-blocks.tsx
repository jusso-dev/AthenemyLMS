import { Link } from '@inertiajs/react';
import { ImageIcon, Quote } from 'lucide-react';

import { CourseCard } from '@/components/courses/course-card';

import { portalButton } from './portal-theme';
import type { PortalBlock, PortalCourse, PortalOrganization } from './types';

export interface BlockContext {
    organization: PortalOrganization;
    courses: PortalCourse[];
    signedIn: boolean;
    catalogVisible: boolean;
    preview: boolean;
}

/** Resolves portal-relative links (`courses`, `p/about`) under `/s/{slug}/`. */
export function portalHref(href: string | undefined, organization: PortalOrganization) {
    if (!href) return `/s/${organization.slug}`;
    if (/^(https?:)?\/\//i.test(href) || href.startsWith('/') || href.startsWith('#')) return href;
    return `/s/${organization.slug}/${href.replace(/^\.?\/?/, '')}`;
}

function SmartLink({ href, className, children }: { href: string; className?: string; children: React.ReactNode }) {
    if (/^https?:\/\//i.test(href)) {
        return (
            <a href={href} className={className} rel="noopener noreferrer">
                {children}
            </a>
        );
    }
    return (
        <Link href={href} className={className}>
            {children}
        </Link>
    );
}

function Section({ children, className = '' }: { children: React.ReactNode; className?: string }) {
    return <section className={`mx-auto w-full max-w-6xl px-4 py-12 sm:px-6 ${className}`}>{children}</section>;
}

function Heading({ eyebrow, heading, body }: { eyebrow?: string; heading?: string; body?: string }) {
    return (
        <div className="mb-8 max-w-2xl">
            {eyebrow ? (
                <div className="mb-2 text-xs font-semibold tracking-widest text-[var(--portal-primary)] uppercase">
                    {eyebrow}
                </div>
            ) : null}
            {heading ? <h2 className="text-2xl font-semibold tracking-tight sm:text-3xl">{heading}</h2> : null}
            {body ? <p className="mt-3 whitespace-pre-line text-muted-foreground">{body}</p> : null}
        </div>
    );
}

function CourseGrid({ courses, limit, ctx }: { courses: PortalCourse[]; limit: number; ctx: BlockContext }) {
    if (!ctx.catalogVisible) {
        return (
            <p className="rounded-lg border border-dashed p-6 text-sm text-muted-foreground">
                Sign in as a member to browse this organisation's courses.
            </p>
        );
    }
    const shown = courses.slice(0, limit);
    if (shown.length === 0) {
        return (
            <p className="rounded-lg border border-dashed p-6 text-sm text-muted-foreground">
                New courses are on the way. Check back soon.
            </p>
        );
    }
    return (
        <div className="grid gap-5 sm:grid-cols-2 lg:grid-cols-3">
            {shown.map((course) => (
                <CourseCard
                    key={course.id}
                    course={course}
                    href={`/s/${ctx.organization.slug}/courses/${course.slug}`}
                />
            ))}
        </div>
    );
}

function Image({ url, alt }: { url?: string; alt?: string }) {
    if (!url) {
        return (
            <div
                className="flex aspect-video w-full items-center justify-center rounded-xl bg-muted text-muted-foreground"
                role="img"
                aria-label={alt ?? 'Image placeholder'}
            >
                <ImageIcon className="h-10 w-10" aria-hidden="true" />
            </div>
        );
    }
    return <img src={url} alt={alt ?? ''} className="aspect-video w-full rounded-xl object-cover" loading="lazy" />;
}

export function PortalBlockView({ block, ctx }: { block: PortalBlock; ctx: BlockContext }) {
    const c = block.config ?? {};
    const org = ctx.organization;

    switch (block.type) {
        case 'hero':
            return (
                <section className="bg-[var(--portal-primary)] text-white">
                    <div className="mx-auto max-w-6xl px-4 py-20 sm:px-6 sm:py-28">
                        {c.eyebrow ? (
                            <div className="mb-3 text-sm font-semibold tracking-widest text-[var(--portal-accent)] uppercase">
                                {c.eyebrow}
                            </div>
                        ) : null}
                        <h1 className="max-w-3xl text-4xl font-semibold tracking-tight sm:text-5xl">{c.heading}</h1>
                        {c.body ? (
                            <p className="mt-5 max-w-2xl text-lg whitespace-pre-line text-white/80">{c.body}</p>
                        ) : null}
                        {c.cta_label ? (
                            <div className="mt-8">
                                <SmartLink href={portalHref(c.cta_href, org)} className={portalButton('accent')}>
                                    {c.cta_label}
                                </SmartLink>
                            </div>
                        ) : null}
                    </div>
                </section>
            );
        case 'featured_courses':
        case 'course_catalog':
            return (
                <Section>
                    <Heading eyebrow={c.eyebrow} heading={c.heading} body={c.body} />
                    <CourseGrid
                        courses={ctx.courses}
                        limit={c.course_limit ?? (block.type === 'featured_courses' ? 3 : 12)}
                        ctx={ctx}
                    />
                </Section>
            );
        case 'rich_text':
            return (
                <Section>
                    <div className="max-w-3xl">
                        {c.heading ? (
                            <h2 className="text-2xl font-semibold tracking-tight sm:text-3xl">{c.heading}</h2>
                        ) : null}
                        {c.body ? (
                            <div className="mt-4 text-base leading-relaxed whitespace-pre-line text-muted-foreground">
                                {c.body}
                            </div>
                        ) : null}
                    </div>
                </Section>
            );
        case 'image':
            return (
                <Section>
                    <figure>
                        <Image url={c.image_url} alt={c.image_alt} />
                        {c.caption ? (
                            <figcaption className="mt-2 text-center text-sm text-muted-foreground">
                                {c.caption}
                            </figcaption>
                        ) : null}
                    </figure>
                </Section>
            );
        case 'image_text':
            return (
                <Section>
                    <div
                        className={`grid items-center gap-10 md:grid-cols-2 ${c.image_side === 'left' ? '' : 'md:[&>*:first-child]:order-2'}`}
                    >
                        <Image url={c.image_url} alt={c.image_alt} />
                        <div>
                            <Heading eyebrow={c.eyebrow} heading={c.heading} body={c.body} />
                            {c.cta_label ? (
                                <SmartLink href={portalHref(c.cta_href, org)} className={portalButton('primary')}>
                                    {c.cta_label}
                                </SmartLink>
                            ) : null}
                        </div>
                    </div>
                </Section>
            );
        case 'faq':
            return (
                <Section>
                    <Heading heading={c.heading} body={c.body} />
                    <div className="divide-y rounded-lg border bg-card">
                        {(c.items ?? []).map((item, index) => (
                            <details key={index} className="group p-4">
                                <summary className="cursor-pointer font-medium">{item.question}</summary>
                                <p className="mt-2 text-sm whitespace-pre-line text-muted-foreground">{item.answer}</p>
                            </details>
                        ))}
                    </div>
                </Section>
            );
        case 'testimonials':
            return (
                <Section>
                    <Heading heading={c.heading} body={c.body} />
                    <div className="grid gap-5 md:grid-cols-2">
                        {(c.items ?? []).map((item, index) => (
                            <figure key={index} className="rounded-xl border bg-card p-6">
                                <Quote className="h-5 w-5 text-[var(--portal-accent)]" aria-hidden="true" />
                                <blockquote className="mt-3 text-lg">{item.quote}</blockquote>
                                {item.author ? (
                                    <figcaption className="mt-3 text-sm text-muted-foreground">
                                        — {item.author}
                                    </figcaption>
                                ) : null}
                            </figure>
                        ))}
                    </div>
                </Section>
            );
        case 'cta':
            return (
                <Section>
                    <div className="rounded-2xl bg-[var(--portal-primary)] px-6 py-12 text-center text-white sm:px-12">
                        <h2 className="text-2xl font-semibold sm:text-3xl">{c.heading}</h2>
                        {c.body ? <p className="mx-auto mt-3 max-w-xl text-white/80">{c.body}</p> : null}
                        {ctx.signedIn ? (
                            <Link href="/dashboard" className={`${portalButton('accent')} mt-6`}>
                                Continue learning
                            </Link>
                        ) : c.cta_label ? (
                            <SmartLink href={portalHref(c.cta_href, org)} className={`${portalButton('accent')} mt-6`}>
                                {c.cta_label}
                            </SmartLink>
                        ) : null}
                    </div>
                </Section>
            );
        case 'login_signup':
            return (
                <Section>
                    <div className="flex flex-col items-start justify-between gap-6 rounded-2xl border bg-card p-8 sm:flex-row sm:items-center">
                        <div>
                            <h2 className="text-xl font-semibold">{c.heading}</h2>
                            {c.body ? <p className="mt-2 text-muted-foreground">{c.body}</p> : null}
                        </div>
                        {ctx.signedIn ? (
                            <Link href="/dashboard" className={portalButton('primary')}>
                                Go to my dashboard
                            </Link>
                        ) : (
                            <div className="flex gap-3">
                                <Link href="/login" className={portalButton('outline')}>
                                    Sign in
                                </Link>
                                <Link href="/register" className={portalButton('primary')}>
                                    Create account
                                </Link>
                            </div>
                        )}
                    </div>
                </Section>
            );
        default:
            return null;
    }
}
