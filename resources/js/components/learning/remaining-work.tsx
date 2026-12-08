export interface PendingItem {
    id: number;
    title: string;
}

export interface Completion {
    total_lessons: number;
    completed_lessons: number;
    missing_assessments: PendingItem[];
    missing_packages: PendingItem[];
}

export function RemainingWork({ completion }: { completion: Completion }) {
    const pending = [
        ...completion.missing_assessments.map((item) => `${item.title} (assessment)`),
        ...completion.missing_packages.map((item) => `${item.title} (SCORM)`),
    ];
    if (pending.length === 0) return null;

    return (
        <span className="mt-1 block text-sm text-muted-foreground">
            Still required: <span className="text-foreground">{pending.join(', ')}</span>
        </span>
    );
}
