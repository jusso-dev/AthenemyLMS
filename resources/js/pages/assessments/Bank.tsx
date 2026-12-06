import { router } from '@inertiajs/react';
import { ArrowLeft, Pencil, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { QuestionEditor } from '@/components/assessments/question-editor';
import { QuestionSummary } from '@/components/assessments/question-summary';
import { manageUrl, type AuthoredQuestion, type CourseRef } from '@/components/assessments/types';
import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { EmptyState, PageHeader } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

interface Bank {
    id: number;
    title: string;
    description: string | null;
    course_id: number | null;
}

type BankQuestion = Omit<AuthoredQuestion, 'position'> & { tags: string[] };

export default function BankPage({
    course,
    bank,
    questions,
}: {
    course: CourseRef;
    bank: Bank;
    questions: BankQuestion[];
}) {
    const [editing, setEditing] = useState<number | null>(null);
    const base = manageUrl(course, `/question-banks/${bank.id}`);

    return (
        <AppLayout title={bank.title}>
            <PageHeader
                eyebrow={bank.course_id ? 'Course question bank' : 'Organization question bank'}
                title={bank.title}
                description={bank.description ?? undefined}
                actions={
                    <>
                        <LinkButton variant="ghost" href={manageUrl(course, '/question-banks')}>
                            <ArrowLeft className="h-4 w-4" /> All banks
                        </LinkButton>
                        <Button
                            variant="destructive"
                            onClick={() =>
                                window.confirm(`Delete "${bank.title}"? Imported copies stay in their assessments.`) &&
                                router.delete(base)
                            }
                        >
                            <Trash2 className="h-4 w-4" /> Delete bank
                        </Button>
                    </>
                }
            />

            <div className="grid max-w-3xl gap-4">
                {questions.length === 0 ? (
                    <EmptyState title="This bank is empty" description="Add your first question below." />
                ) : null}
                {questions.map((question, index) => (
                    <Card key={question.id}>
                        <CardContent className="pt-6">
                            {editing === question.id ? (
                                <QuestionEditor
                                    action={`${base}/questions/${question.id}`}
                                    question={question}
                                    onDone={() => setEditing(null)}
                                />
                            ) : (
                                <div className="flex gap-4">
                                    <div className="min-w-0 flex-1">
                                        <QuestionSummary question={question} index={index} />
                                    </div>
                                    <div className="flex shrink-0 flex-col gap-1">
                                        <Button
                                            variant="ghost"
                                            size="icon"
                                            aria-label="Edit question"
                                            onClick={() => setEditing(question.id)}
                                        >
                                            <Pencil className="h-4 w-4" />
                                        </Button>
                                        <Button
                                            variant="ghost"
                                            size="icon"
                                            aria-label="Delete question"
                                            onClick={() =>
                                                window.confirm('Delete this bank question?') &&
                                                router.delete(`${base}/questions/${question.id}`, {
                                                    preserveScroll: true,
                                                })
                                            }
                                        >
                                            <Trash2 className="h-4 w-4" />
                                        </Button>
                                    </div>
                                </div>
                            )}
                        </CardContent>
                    </Card>
                ))}
                <Card>
                    <CardHeader>
                        <CardTitle>Add a question</CardTitle>
                    </CardHeader>
                    <CardContent>
                        <QuestionEditor action={`${base}/questions`} />
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
