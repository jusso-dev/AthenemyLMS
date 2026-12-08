import { Form } from '@inertiajs/react';
import { ExternalLink, Trash2 } from 'lucide-react';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, Input, Select, Textarea } from '@/components/ui/form';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

interface Props {
    course: { id: number; title: string; slug: string };
    links: {
        id: number;
        title: string;
        description: string | null;
        section_id: number | null;
        tool: string;
        graded: boolean;
    }[];
    tools: { id: number; name: string; deep_linking: boolean }[];
    sections: { id: number; title: string }[];
}

export default function CourseLinks({ course, links, tools, sections }: Props) {
    const sectionTitle = (id: number | null) => sections.find((section) => section.id === id)?.title ?? 'Unplaced';
    const deepLinkTools = tools.filter((tool) => tool.deep_linking);

    return (
        <AppLayout title={`External tools — ${course.title}`}>
            <PageHeader
                eyebrow={course.title}
                title="External tool activities"
                description="LTI 1.3 activities learners launch from the course. Graded activities report scores to the gradebook."
            />
            {tools.length === 0 ? (
                <EmptyState title="No tools available" description="Ask a site admin to register an LTI tool first." />
            ) : (
                <div className="mb-8 grid gap-6 lg:grid-cols-2">
                    <Card>
                        <CardHeader>
                            <CardTitle>Add an activity</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <Form
                                action={`/dashboard/courses/${course.slug}/lti`}
                                method="post"
                                resetOnSuccess
                                className="grid gap-4"
                            >
                                {({ errors, processing }) => (
                                    <>
                                        <Field label="Tool" htmlFor="lti_tool_id" error={errors.lti_tool_id}>
                                            <Select id="lti_tool_id" name="lti_tool_id" required>
                                                {tools.map((tool) => (
                                                    <option key={tool.id} value={tool.id}>
                                                        {tool.name}
                                                    </option>
                                                ))}
                                            </Select>
                                        </Field>
                                        <Field label="Title" htmlFor="link-title" error={errors.title}>
                                            <Input id="link-title" name="title" required maxLength={255} />
                                        </Field>
                                        <Field
                                            label="Description"
                                            htmlFor="link-description"
                                            error={errors.description}
                                        >
                                            <Textarea id="link-description" name="description" maxLength={2000} />
                                        </Field>
                                        <Field
                                            label="Launch URL (optional)"
                                            htmlFor="link-url"
                                            error={errors.url}
                                            hint="Leave blank to use the tool's default launch URL."
                                        >
                                            <Input id="link-url" name="url" type="url" />
                                        </Field>
                                        <Field label="Section" htmlFor="link-section" error={errors.section_id}>
                                            <Select id="link-section" name="section_id" defaultValue="">
                                                <option value="">No section</option>
                                                {sections.map((section) => (
                                                    <option key={section.id} value={section.id}>
                                                        {section.title}
                                                    </option>
                                                ))}
                                            </Select>
                                        </Field>
                                        <Field
                                            label="Maximum score (optional)"
                                            htmlFor="link-score"
                                            error={errors.score_maximum}
                                            hint="Set this to create a gradebook column."
                                        >
                                            <Input
                                                id="link-score"
                                                name="score_maximum"
                                                type="number"
                                                min={1}
                                                max={10000}
                                            />
                                        </Field>
                                        <div>
                                            <Button type="submit" disabled={processing}>
                                                Add activity
                                            </Button>
                                        </div>
                                    </>
                                )}
                            </Form>
                        </CardContent>
                    </Card>
                    {deepLinkTools.length > 0 ? (
                        <Card className="h-fit">
                            <CardHeader>
                                <CardTitle>Pick content from a tool</CardTitle>
                                <CardDescription>
                                    Opens the tool's content picker (LTI deep linking). Chosen items come back as
                                    activities.
                                </CardDescription>
                            </CardHeader>
                            <CardContent>
                                <Form
                                    action={`/dashboard/courses/${course.slug}/lti/deep-links`}
                                    method="post"
                                    className="flex flex-wrap items-end gap-3"
                                >
                                    <Field label="Tool" htmlFor="deep-link-tool">
                                        <Select id="deep-link-tool" name="lti_tool_id">
                                            {deepLinkTools.map((tool) => (
                                                <option key={tool.id} value={tool.id}>
                                                    {tool.name}
                                                </option>
                                            ))}
                                        </Select>
                                    </Field>
                                    <Button type="submit" variant="outline">
                                        <ExternalLink className="h-4 w-4" aria-hidden="true" /> Open picker
                                    </Button>
                                </Form>
                            </CardContent>
                        </Card>
                    ) : null}
                </div>
            )}
            <Table>
                <thead>
                    <tr>
                        <Th>Activity</Th>
                        <Th>Tool</Th>
                        <Th>Section</Th>
                        <Th>Graded</Th>
                        <Th>
                            <span className="sr-only">Actions</span>
                        </Th>
                    </tr>
                </thead>
                <tbody>
                    {links.length === 0 ? (
                        <tr>
                            <Td colSpan={5} className="text-muted-foreground">
                                No external activities yet.
                            </Td>
                        </tr>
                    ) : null}
                    {links.map((link) => (
                        <tr key={link.id}>
                            <Td className="font-medium">{link.title}</Td>
                            <Td>{link.tool}</Td>
                            <Td>{sectionTitle(link.section_id)}</Td>
                            <Td>
                                {link.graded ? (
                                    <Badge variant="success">Graded</Badge>
                                ) : (
                                    <Badge variant="outline">No</Badge>
                                )}
                            </Td>
                            <Td>
                                <Form action={`/dashboard/courses/${course.slug}/lti/${link.id}`} method="delete">
                                    <Button
                                        type="submit"
                                        variant="ghost"
                                        size="icon"
                                        aria-label={`Remove ${link.title}`}
                                    >
                                        <Trash2 className="h-4 w-4" aria-hidden="true" />
                                    </Button>
                                </Form>
                            </Td>
                        </tr>
                    ))}
                </tbody>
            </Table>
        </AppLayout>
    );
}
