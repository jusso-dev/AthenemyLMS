import { Form, Link } from '@inertiajs/react';
import { BookOpen, FileUp, FolderTree, LibraryBig, Plus, Search } from 'lucide-react';

import { StatusBadge } from '@/components/authoring/course-nav';
import { Pagination } from '@/components/authoring/pagination';
import type { CourseStatus, CourseVisibility, Page } from '@/components/authoring/types';
import { Badge } from '@/components/ui/badge';
import { LinkButton } from '@/components/ui/button';
import { Input } from '@/components/ui/form';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { cn, formatDate, formatMoney } from '@/lib/utils';

interface CourseRow {
    id: number;
    title: string;
    slug: string;
    status: CourseStatus;
    visibility: CourseVisibility;
    organization: string | null;
    instructor: string;
    price_cents: number;
    currency: string;
    enrollments: number;
    source_template_id: string | null;
    updated_at: string;
}

interface Props {
    courses: Page<CourseRow>;
    filters: { status: CourseStatus | null; q: string };
    counts: { all: number; draft: number; published: number; archived: number };
    can_manage_categories: boolean;
}

const tabs: { status: CourseStatus | null; label: string; key: keyof Props['counts'] }[] = [
    { status: null, label: 'All', key: 'all' },
    { status: 'draft', label: 'Drafts', key: 'draft' },
    { status: 'published', label: 'Published', key: 'published' },
    { status: 'archived', label: 'Archived', key: 'archived' },
];

export default function CoursesIndex({ courses, filters, counts, can_manage_categories }: Props) {
    const query = (status: CourseStatus | null) => {
        const params = new URLSearchParams();
        if (status) params.set('status', status);
        if (filters.q) params.set('q', filters.q);
        const text = params.toString();
        return `/dashboard/courses${text ? `?${text}` : ''}`;
    };

    return (
        <AppLayout title="Manage courses">
            <PageHeader
                eyebrow="Teach"
                title="Courses"
                description="Create, organise, publish, and run the courses you manage."
                actions={
                    <>
                        <LinkButton href="/dashboard/library" variant="outline">
                            <LibraryBig className="h-4 w-4" aria-hidden="true" /> Course library
                        </LinkButton>
                        {can_manage_categories ? (
                            <LinkButton href="/dashboard/courses/categories" variant="outline">
                                <FolderTree className="h-4 w-4" aria-hidden="true" /> Categories
                            </LinkButton>
                        ) : null}
                        <LinkButton href="/dashboard/courses/import" variant="outline">
                            <FileUp className="h-4 w-4" aria-hidden="true" /> Import
                        </LinkButton>
                        <LinkButton href="/dashboard/courses/create">
                            <Plus className="h-4 w-4" aria-hidden="true" /> New course
                        </LinkButton>
                    </>
                }
            />

            <div className="mb-4 flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
                <nav aria-label="Filter by status" className="flex flex-wrap gap-1">
                    {tabs.map((tab) => {
                        const active = (filters.status ?? null) === tab.status;
                        return (
                            <Link
                                key={tab.key}
                                href={query(tab.status)}
                                preserveState
                                aria-current={active ? 'page' : undefined}
                                className={cn(
                                    'rounded-md px-3 py-1.5 text-sm font-medium text-muted-foreground hover:bg-muted hover:text-foreground',
                                    active && 'bg-foreground text-background hover:bg-foreground hover:text-background',
                                )}
                            >
                                {tab.label} <span className="tabular-nums">({counts[tab.key]})</span>
                            </Link>
                        );
                    })}
                </nav>
                <Form
                    action="/dashboard/courses"
                    method="get"
                    className="relative w-full sm:max-w-xs"
                    options={{ preserveState: true }}
                >
                    <Search
                        className="pointer-events-none absolute top-3 left-3 h-4 w-4 text-muted-foreground"
                        aria-hidden="true"
                    />
                    {filters.status ? <input type="hidden" name="status" value={filters.status} /> : null}
                    <Input
                        type="search"
                        name="q"
                        defaultValue={filters.q}
                        placeholder="Search title or slug"
                        aria-label="Search courses"
                        className="pl-9"
                    />
                </Form>
            </div>

            {courses.data.length === 0 ? (
                <EmptyState
                    icon={<BookOpen className="h-8 w-8" />}
                    title={counts.all === 0 ? 'No courses yet' : 'No courses match these filters'}
                    description={
                        counts.all === 0
                            ? 'Start from a blank course, a library template, or an export from another Athenemy site.'
                            : 'Try another status or search term.'
                    }
                    action={
                        counts.all === 0 ? (
                            <div className="flex gap-2">
                                <LinkButton href="/dashboard/courses/create" size="sm">
                                    New course
                                </LinkButton>
                                <LinkButton href="/dashboard/library" size="sm" variant="outline">
                                    Browse templates
                                </LinkButton>
                            </div>
                        ) : null
                    }
                />
            ) : (
                <>
                    <Table>
                        <thead>
                            <tr>
                                <Th>Course</Th>
                                <Th>Status</Th>
                                <Th className="hidden md:table-cell">Owner</Th>
                                <Th className="text-right">Learners</Th>
                                <Th className="hidden text-right sm:table-cell">Price</Th>
                                <Th className="hidden lg:table-cell">Updated</Th>
                            </tr>
                        </thead>
                        <tbody>
                            {courses.data.map((course) => (
                                <tr key={course.id} className="hover:bg-muted/40">
                                    <Td>
                                        <Link
                                            href={`/dashboard/courses/${course.slug}/edit`}
                                            className="font-medium hover:underline"
                                        >
                                            {course.title}
                                        </Link>
                                        <div className="mt-1 flex flex-wrap gap-2 text-xs text-muted-foreground">
                                            <span>/{course.slug}</span>
                                            {course.visibility !== 'public' ? (
                                                <Badge variant="outline">{course.visibility}</Badge>
                                            ) : null}
                                            {course.source_template_id ? <Badge variant="gold">Template</Badge> : null}
                                        </div>
                                    </Td>
                                    <Td>
                                        <StatusBadge status={course.status} />
                                    </Td>
                                    <Td className="hidden md:table-cell">
                                        <div>{course.organization ?? 'Personal'}</div>
                                        <div className="text-xs text-muted-foreground">{course.instructor}</div>
                                    </Td>
                                    <Td className="text-right tabular-nums">
                                        <Link
                                            href={`/dashboard/courses/${course.slug}/participants`}
                                            className="hover:underline"
                                        >
                                            {course.enrollments}
                                        </Link>
                                    </Td>
                                    <Td className="hidden text-right tabular-nums sm:table-cell">
                                        {course.price_cents === 0
                                            ? 'Free'
                                            : formatMoney(course.price_cents, course.currency)}
                                    </Td>
                                    <Td className="hidden text-muted-foreground lg:table-cell">
                                        {formatDate(course.updated_at)}
                                    </Td>
                                </tr>
                            ))}
                        </tbody>
                    </Table>
                    <Pagination links={courses.links} />
                </>
            )}
        </AppLayout>
    );
}
