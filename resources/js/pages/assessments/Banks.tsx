import { Form, Link } from '@inertiajs/react';
import { LibraryBig } from 'lucide-react';

import { CourseTabs } from '@/components/assessments/course-tabs';
import { manageUrl, type CourseRef } from '@/components/assessments/types';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox, Field, Input, Textarea } from '@/components/ui/form';
import { EmptyState, PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

interface BankRow {
    id: number;
    title: string;
    description: string | null;
    shared: boolean;
    questions: number;
}

export default function Banks({
    course,
    banks,
    can_share,
}: {
    course: CourseRef;
    banks: BankRow[];
    can_share: boolean;
}) {
    return (
        <AppLayout title={`Question banks · ${course.title}`}>
            <PageHeader
                eyebrow={course.title}
                title="Question banks"
                description="Reusable questions you can import into any assessment in this course."
            />
            <CourseTabs course={course} active="banks" />

            <div className="grid gap-6 lg:grid-cols-[1fr_22rem]">
                <div className="grid content-start gap-3">
                    {banks.length === 0 ? (
                        <EmptyState
                            icon={<LibraryBig className="h-8 w-8" />}
                            title="No question banks yet"
                            description="Build a bank once and draw from it across quizzes."
                        />
                    ) : (
                        banks.map((bank) => (
                            <Link
                                key={bank.id}
                                href={manageUrl(course, `/question-banks/${bank.id}`)}
                                className="rounded-lg border bg-card p-4 transition-colors hover:border-gold focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
                            >
                                <div className="flex items-center justify-between gap-2">
                                    <span className="font-medium">{bank.title}</span>
                                    <div className="flex gap-1">
                                        {bank.shared ? <Badge variant="gold">Organization</Badge> : null}
                                        <Badge variant="secondary">{bank.questions} questions</Badge>
                                    </div>
                                </div>
                                {bank.description ? (
                                    <p className="mt-1 text-sm text-muted-foreground">{bank.description}</p>
                                ) : null}
                            </Link>
                        ))
                    )}
                </div>

                <Card>
                    <CardHeader>
                        <CardTitle>New bank</CardTitle>
                        <CardDescription>
                            Course banks stay with this course; organization banks are shared with your colleagues.
                        </CardDescription>
                    </CardHeader>
                    <CardContent>
                        <Form action={manageUrl(course, '/question-banks')} method="post" className="grid gap-3">
                            {({ errors, processing }) => (
                                <>
                                    <Field label="Title" htmlFor="bank-title" error={errors.title}>
                                        <Input id="bank-title" name="title" required />
                                    </Field>
                                    <Field label="Description" htmlFor="bank-description" error={errors.description}>
                                        <Textarea id="bank-description" name="description" className="min-h-16" />
                                    </Field>
                                    {can_share ? (
                                        <Checkbox name="shared" value="1" label="Share with my organization" />
                                    ) : null}
                                    {errors.shared ? <p className="text-sm text-destructive">{errors.shared}</p> : null}
                                    <Button type="submit" disabled={processing}>
                                        Create bank
                                    </Button>
                                </>
                            )}
                        </Form>
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
