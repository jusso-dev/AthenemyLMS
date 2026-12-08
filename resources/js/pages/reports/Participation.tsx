import { LinkButton } from '@/components/ui/button';
import { EmptyState, PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';
import { formatDateTime } from '@/lib/utils';

interface Learner {
    id: number;
    name: string;
    email: string;
    role: string;
    status: string;
    lessons_viewed: number;
    lessons_completed: number;
    submissions: number;
    posts: number;
    last_active_at: string | null;
}

interface Props {
    course: { id: number; title: string; slug: string };
    learners: Learner[];
}

export default function Participation({ course, learners }: Props) {
    return (
        <AppLayout title={`Participation — ${course.title}`} wide>
            <PageHeader
                eyebrow={course.title}
                title="Course participation"
                description="Who is taking part: lessons opened and completed, submissions, discussion posts and last activity."
                actions={
                    <LinkButton href={`/dashboard/courses/${course.slug}/gradebook`} variant="outline">
                        Gradebook
                    </LinkButton>
                }
            />
            {learners.length === 0 ? (
                <EmptyState title="No participants yet" />
            ) : (
                <Table>
                    <thead>
                        <tr>
                            <Th>Learner</Th>
                            <Th>Role</Th>
                            <Th>Status</Th>
                            <Th className="text-right">Lessons opened</Th>
                            <Th className="text-right">Completed</Th>
                            <Th className="text-right">Submissions</Th>
                            <Th className="text-right">Posts</Th>
                            <Th>Last active</Th>
                        </tr>
                    </thead>
                    <tbody>
                        {learners.map((learner) => (
                            <tr key={learner.id}>
                                <Td>
                                    <span className="font-medium">{learner.name}</span>
                                    <span className="block text-xs text-muted-foreground">{learner.email}</span>
                                </Td>
                                <Td className="capitalize">{learner.role}</Td>
                                <Td className="capitalize">{learner.status}</Td>
                                <Td className="text-right tabular-nums">{learner.lessons_viewed}</Td>
                                <Td className="text-right tabular-nums">{learner.lessons_completed}</Td>
                                <Td className="text-right tabular-nums">{learner.submissions}</Td>
                                <Td className="text-right tabular-nums">{learner.posts}</Td>
                                <Td className={learner.last_active_at ? '' : 'text-muted-foreground'}>
                                    {learner.last_active_at ? formatDateTime(learner.last_active_at) : 'Never'}
                                </Td>
                            </tr>
                        ))}
                    </tbody>
                </Table>
            )}
        </AppLayout>
    );
}
