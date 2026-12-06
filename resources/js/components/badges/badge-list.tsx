import { Link } from '@inertiajs/react';
import { Award } from 'lucide-react';

import { Badge } from '@/components/ui/badge';
import { EmptyState, Table, Td, Th } from '@/components/ui/misc';

import type { BadgeRow } from './types';

const statusVariant = { active: 'success', draft: 'secondary', archived: 'warning' } as const;

export function BadgeList({ badges, showCourse = false }: { badges: BadgeRow[]; showCourse?: boolean }) {
    if (badges.length === 0) {
        return (
            <EmptyState
                icon={<Award className="h-8 w-8" />}
                title="No badges yet"
                description="Create a badge to recognise course completions, passed assessments, or competencies."
            />
        );
    }

    return (
        <Table>
            <thead>
                <tr>
                    <Th>Badge</Th>
                    {showCourse ? <Th>Course</Th> : null}
                    <Th>Status</Th>
                    <Th>Expiry</Th>
                    <Th className="text-right">Awarded</Th>
                </tr>
            </thead>
            <tbody>
                {badges.map((badge) => (
                    <tr key={badge.id}>
                        <Td>
                            <div className="flex items-center gap-3">
                                <img
                                    src={`/badges/${badge.uuid}/image`}
                                    alt=""
                                    className="h-10 w-10 rounded-full object-contain"
                                    loading="lazy"
                                />
                                <div className="min-w-0">
                                    <Link
                                        href={`/dashboard/badges/${badge.id}`}
                                        className="font-medium hover:underline"
                                    >
                                        {badge.name}
                                    </Link>
                                    <p className="truncate text-xs text-muted-foreground">{badge.description}</p>
                                </div>
                            </div>
                        </Td>
                        {showCourse ? <Td>{badge.course_title ?? 'Organisation-wide'}</Td> : null}
                        <Td>
                            <Badge variant={statusVariant[badge.status]} className="capitalize">
                                {badge.status}
                            </Badge>
                        </Td>
                        <Td>{badge.expiry_days ? `${badge.expiry_days} days` : 'Never'}</Td>
                        <Td className="text-right tabular-nums">{badge.awarded}</Td>
                    </tr>
                ))}
            </tbody>
        </Table>
    );
}
