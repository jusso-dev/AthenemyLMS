import { Award, Download, Printer, ShieldCheck } from 'lucide-react';

import { Button, LinkButton } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { EmptyState, PageHeader } from '@/components/ui/misc';
import { type Completion, RemainingWork } from '@/components/learning/remaining-work';
import AppLayout from '@/layouts/app-layout';
import { formatDate } from '@/lib/utils';

interface Props {
    course: { title: string; slug: string; certificates_enabled: boolean };
    certificate: {
        number: string;
        recipient: string;
        course: string;
        issuer: string;
        issued_at: string;
        verify_url: string;
    } | null;
    completion: Completion;
}

export default function LearnerCertificate({ course, certificate, completion }: Props) {
    return (
        <AppLayout title={`Certificate — ${course.title}`}>
            <div className="print:hidden">
                <PageHeader
                    eyebrow={course.title}
                    title="Certificate"
                    actions={
                        certificate ? (
                            <>
                                <Button variant="outline" onClick={() => window.print()}>
                                    <Printer className="h-4 w-4" aria-hidden="true" /> Print
                                </Button>
                                <a
                                    href={`/learn/${course.slug}/certificate/pdf`}
                                    className="inline-flex h-10 items-center justify-center gap-2 rounded-md bg-primary px-4 text-sm font-medium text-primary-foreground hover:bg-primary-dark focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:outline-none"
                                >
                                    <Download className="h-4 w-4" aria-hidden="true" /> Download PDF
                                </a>
                            </>
                        ) : (
                            <LinkButton href={`/learn/${course.slug}`} variant="outline">
                                Back to course
                            </LinkButton>
                        )
                    }
                />
            </div>

            {certificate ? (
                <>
                    <div
                        id="certificate"
                        className="mx-auto aspect-[1.414] w-full max-w-4xl border-[6px] border-double border-gold bg-[#fbfaf5] p-6 text-center text-navy shadow-sm sm:p-12 print:max-w-none print:border-gold print:shadow-none"
                    >
                        <div className="flex h-full flex-col items-center justify-between">
                            <div>
                                <p className="text-xs font-semibold tracking-[0.3em] sm:text-sm">ATHENEMY</p>
                                <h2 className="mt-2 font-serif text-xl font-semibold sm:text-5xl">
                                    Certificate of Completion
                                </h2>
                            </div>
                            <div>
                                <p className="text-sm text-muted-foreground">This certifies that</p>
                                <p className="mt-2 border-b border-gold px-8 pb-2 font-serif text-xl font-semibold sm:text-4xl">
                                    {certificate.recipient}
                                </p>
                                <p className="mt-3 text-sm text-muted-foreground">has successfully completed</p>
                                <p className="mt-2 font-serif text-lg font-semibold sm:text-2xl">
                                    {certificate.course}
                                </p>
                            </div>
                            <div className="grid w-full grid-cols-2 gap-8 text-sm">
                                <div>
                                    <p className="border-b border-gold pb-1 font-semibold">
                                        {formatDate(certificate.issued_at, { dateStyle: 'long' })}
                                    </p>
                                    <p className="mt-1 text-xs text-muted-foreground">Date issued</p>
                                </div>
                                <div>
                                    <p className="border-b border-gold pb-1 font-semibold">{certificate.issuer}</p>
                                    <p className="mt-1 text-xs text-muted-foreground">Instructor</p>
                                </div>
                            </div>
                            <p className="font-mono text-[10px] text-muted-foreground sm:text-xs">
                                Certificate no. {certificate.number} · Verify at {certificate.verify_url}
                            </p>
                        </div>
                    </div>
                    <p className="mt-4 flex items-center justify-center gap-2 text-sm text-muted-foreground print:hidden">
                        <ShieldCheck className="h-4 w-4" aria-hidden="true" />
                        Anyone can verify this certificate at{' '}
                        <a
                            href={`/certificates/${certificate.number}`}
                            className="text-primary underline-offset-4 hover:underline"
                        >
                            /certificates/{certificate.number}
                        </a>
                    </p>
                </>
            ) : (
                <Card>
                    <CardContent className="p-6">
                        <EmptyState
                            icon={<Award className="h-8 w-8" />}
                            title={
                                course.certificates_enabled
                                    ? 'Your certificate is not ready yet'
                                    : "This course doesn't issue certificates"
                            }
                            description={
                                course.certificates_enabled ? (
                                    <>
                                        {completion.completed_lessons} of {completion.total_lessons} lessons complete.
                                        <RemainingWork completion={completion} />
                                    </>
                                ) : undefined
                            }
                            action={
                                <LinkButton href={`/learn/${course.slug}`} size="sm">
                                    Continue the course
                                </LinkButton>
                            }
                        />
                    </CardContent>
                </Card>
            )}
        </AppLayout>
    );
}
