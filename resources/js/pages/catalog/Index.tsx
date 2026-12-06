import { router } from '@inertiajs/react';
import { Search, SearchX } from 'lucide-react';
import { type FormEvent, useState } from 'react';

import { type PaginationLink, Pagination } from '@/components/catalog/pagination';
import { CourseCard, type CourseCardData } from '@/components/courses/course-card';
import { Button, LinkButton } from '@/components/ui/button';
import { Input, Label, Select } from '@/components/ui/form';
import { EmptyState } from '@/components/ui/misc';
import { useT } from '@/i18n';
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
    const t = useT();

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
        <PublicLayout title={t('catalog.page_title')}>
            <section className="border-b bg-card">
                <div className="mx-auto max-w-6xl px-4 py-10 sm:px-6">
                    <p className="text-sm font-medium tracking-wide text-gold-ink uppercase">{t('catalog.eyebrow')}</p>
                    <h1 className="mt-1 font-serif text-3xl font-semibold tracking-tight sm:text-4xl">
                        {t('catalog.title')}
                    </h1>
                    <p className="mt-2 max-w-2xl text-muted-foreground">{t('catalog.description')}</p>

                    <form
                        onSubmit={submit}
                        role="search"
                        className="mt-6 grid gap-3 md:grid-cols-[1fr_auto_auto_auto_auto] md:items-end"
                    >
                        <div className="grid gap-1.5">
                            <Label htmlFor="search">{t('catalog.search')}</Label>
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
                                    placeholder={t('catalog.search_placeholder')}
                                    className="pl-9"
                                    maxLength={100}
                                />
                            </div>
                        </div>
                        <div className="grid gap-1.5">
                            <Label htmlFor="category">{t('catalog.category')}</Label>
                            <Select
                                id="category"
                                value={filters.category ?? ''}
                                onChange={(event) => apply({ category: event.target.value || null })}
                            >
                                <option value="">{t('catalog.all_categories')}</option>
                                {categories.map((category) => (
                                    <option key={category.slug} value={category.slug}>
                                        {`${'\u00a0\u00a0'.repeat(category.depth)}${category.depth > 0 ? '└ ' : ''}${category.name}`}
                                    </option>
                                ))}
                            </Select>
                        </div>
                        <div className="grid gap-1.5">
                            <Label htmlFor="level">{t('catalog.level')}</Label>
                            <Select
                                id="level"
                                value={filters.level ?? ''}
                                onChange={(event) => apply({ level: event.target.value || null })}
                            >
                                <option value="">{t('catalog.all_levels')}</option>
                                {levels.map((level) => (
                                    <option key={level} value={level}>
                                        {level}
                                    </option>
                                ))}
                            </Select>
                        </div>
                        <div className="grid gap-1.5">
                            <Label htmlFor="price">{t('catalog.price')}</Label>
                            <Select
                                id="price"
                                value={filters.price ?? ''}
                                onChange={(event) => apply({ price: (event.target.value || null) as Filters['price'] })}
                            >
                                <option value="">{t('catalog.any_price')}</option>
                                <option value="free">{t('catalog.free')}</option>
                                <option value="paid">{t('catalog.paid')}</option>
                            </Select>
                        </div>
                        <Button type="submit">{t('catalog.search')}</Button>
                    </form>
                </div>
            </section>

            <section className="mx-auto max-w-6xl px-4 py-10 sm:px-6">
                <div className="mb-4 flex items-center justify-between gap-4">
                    <p className="text-sm text-muted-foreground" aria-live="polite">
                        {t(hasFilters ? 'catalog.count_filtered' : 'catalog.count', { count: courses.total })}
                    </p>
                    {hasFilters ? (
                        <LinkButton href="/courses" variant="link" size="sm" onClick={() => setSearch('')}>
                            {t('catalog.clear_filters')}
                        </LinkButton>
                    ) : null}
                </div>

                {courses.data.length === 0 ? (
                    <EmptyState
                        icon={<SearchX className="h-8 w-8" />}
                        title={t('catalog.empty_title')}
                        description={hasFilters ? t('catalog.empty_filtered') : t('catalog.empty')}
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
