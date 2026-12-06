import { router } from '@inertiajs/react';
import { Search, SearchX } from 'lucide-react';
import { type FormEvent, useState } from 'react';

import { type PaginationLink, Pagination } from '@/components/catalog/pagination';
import { CourseCard, type CourseCardData } from '@/components/courses/course-card';
import { Button, LinkButton } from '@/components/ui/button';
import { Input, Label, Select } from '@/components/ui/form';
import { EmptyState } from '@/components/ui/misc';
import PublicLayout from '@/layouts/public-layout';

interface Filters {
    search: string | null;
    category: string | null;
    level: string | null;
    price: 'free' | 'paid' | null;
}

interface Props {
    courses: {
        data: CourseCardData[];
        total: number;
        current_page: number;
        last_page: number;
        links: PaginationLink[];
    };
    filters: Filters;
    categories: { name: string; slug: string; depth: number }[];
    levels: string[];
}

export default function CatalogIndex({ courses, filters, categories, levels }: Props) {
    const [search, setSearch] = useState(filters.search ?? '');
    const hasFilters = Boolean(filters.search || filters.category || filters.level || filters.price);

    function apply(next: Partial<Filters>) {
        const merged = { ...filters, search: search || null, ...next };
        const query = Object.fromEntries(Object.entries(merged).filter(([, value]) => value));
        router.get('/courses', query, { preserveState: true, preserveScroll: true, replace: true });
    }

    function submit(event: FormEvent) {
        event.preventDefault();
        apply({ search: search || null });
    }

    return (
        <PublicLayout title="Course catalogue — Athenemy">
            <section className="border-b bg-card">
                <div className="mx-auto max-w-6xl px-4 py-10 sm:px-6">
                    <p className="text-sm font-medium tracking-wide text-gold uppercase">Catalogue</p>
                    <h1 className="mt-1 font-serif text-3xl font-semibold tracking-tight sm:text-4xl">
                        Find your next course
                    </h1>
                    <p className="mt-2 max-w-2xl text-muted-foreground">
                        Browse published courses, preview lessons and enrol in a click.
                    </p>

                    <form
                        onSubmit={submit}
                        role="search"
                        className="mt-6 grid gap-3 md:grid-cols-[1fr_auto_auto_auto_auto] md:items-end"
                    >
                        <div className="grid gap-1.5">
                            <Label htmlFor="search">Search</Label>
                            <div className="relative">
                                <Search
                                    className="pointer-events-none absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-muted-foreground"
                                    aria-hidden="true"
                                />
                                <Input
                                    id="search"
                                    type="search"
                                    value={search}
                                    onChange={(event) => setSearch(event.target.value)}
                                    placeholder="Course title or topic"
                                    className="pl-9"
                                    maxLength={100}
                                />
                            </div>
                        </div>
                        <div className="grid gap-1.5">
                            <Label htmlFor="category">Category</Label>
                            <Select
                                id="category"
                                value={filters.category ?? ''}
                                onChange={(event) => apply({ category: event.target.value || null })}
                            >
                                <option value="">All categories</option>
                                {categories.map((category) => (
                                    <option key={category.slug} value={category.slug}>
                                        {`${'\u00a0\u00a0'.repeat(category.depth)}${category.depth > 0 ? '└ ' : ''}${category.name}`}
                                    </option>
                                ))}
                            </Select>
                        </div>
                        <div className="grid gap-1.5">
                            <Label htmlFor="level">Level</Label>
                            <Select
                                id="level"
                                value={filters.level ?? ''}
                                onChange={(event) => apply({ level: event.target.value || null })}
                            >
                                <option value="">All levels</option>
                                {levels.map((level) => (
                                    <option key={level} value={level}>
                                        {level}
                                    </option>
                                ))}
                            </Select>
                        </div>
                        <div className="grid gap-1.5">
                            <Label htmlFor="price">Price</Label>
                            <Select
                                id="price"
                                value={filters.price ?? ''}
                                onChange={(event) => apply({ price: (event.target.value || null) as Filters['price'] })}
                            >
                                <option value="">Any price</option>
                                <option value="free">Free</option>
                                <option value="paid">Paid</option>
                            </Select>
                        </div>
                        <Button type="submit">Search</Button>
                    </form>
                </div>
            </section>

            <section className="mx-auto max-w-6xl px-4 py-10 sm:px-6">
                <div className="mb-4 flex items-center justify-between gap-4">
                    <p className="text-sm text-muted-foreground" aria-live="polite">
                        {courses.total} {courses.total === 1 ? 'course' : 'courses'}
                        {hasFilters ? ' match your filters' : ''}
                    </p>
                    {hasFilters ? (
                        <LinkButton href="/courses" variant="link" size="sm" onClick={() => setSearch('')}>
                            Clear filters
                        </LinkButton>
                    ) : null}
                </div>

                {courses.data.length === 0 ? (
                    <EmptyState
                        icon={<SearchX className="h-8 w-8" />}
                        title="No courses found"
                        description={
                            hasFilters
                                ? 'Try a different search or remove a filter.'
                                : 'Published courses will appear here.'
                        }
                    />
                ) : (
                    <div className="grid gap-6 sm:grid-cols-2 lg:grid-cols-3">
                        {courses.data.map((course) => (
                            <CourseCard key={course.id} course={course} />
                        ))}
                    </div>
                )}

                <Pagination links={courses.links} />
            </section>
        </PublicLayout>
    );
}
