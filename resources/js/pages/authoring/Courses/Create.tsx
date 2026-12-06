import { LibraryBig } from 'lucide-react';

import { CourseForm } from '@/components/authoring/course-form';
import type { CategoryOption, OrganizationOption } from '@/components/authoring/types';
import { LinkButton } from '@/components/ui/button';
import { PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

interface Props {
    organizations: OrganizationOption[];
    categories: CategoryOption[];
}

export default function CreateCourse({ organizations, categories }: Props) {
    return (
        <AppLayout title="New course">
            <PageHeader
                eyebrow="Teach"
                title="New course"
                description="Courses start as drafts. Publish when the readiness checklist is complete."
                actions={
                    <LinkButton href="/dashboard/library" variant="outline">
                        <LibraryBig className="h-4 w-4" aria-hidden="true" /> Start from a template
                    </LinkButton>
                }
            />
            <CourseForm
                action="/dashboard/courses"
                method="post"
                organizations={organizations}
                categories={categories}
                submitLabel="Create draft course"
            />
        </AppLayout>
    );
}
