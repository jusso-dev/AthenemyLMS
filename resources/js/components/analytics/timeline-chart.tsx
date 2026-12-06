export interface TimelinePoint {
    period: string;
    enrollments: number;
    completions: number;
}

const formatter = (unit: string) =>
    new Intl.DateTimeFormat(
        undefined,
        unit === 'month' ? { month: 'short', year: '2-digit' } : { month: 'short', day: 'numeric', timeZone: 'UTC' },
    );

/** Accessible bar chart: SVG for sighted users, a data table for assistive technology. */
export function TimelineChart({ points, unit }: { points: TimelinePoint[]; unit: string }) {
    const format = formatter(unit);
    const max = Math.max(1, ...points.map((point) => Math.max(point.enrollments, point.completions)));
    const width = 640;
    const height = 200;
    const gap = 4;
    const slot = width / Math.max(points.length, 1);
    const bar = Math.max(2, (slot - gap) / 2);

    return (
        <figure className="relative grid gap-3 overflow-hidden">
            <svg
                viewBox={`0 0 ${width} ${height + 24}`}
                className="h-56 w-full"
                role="img"
                aria-labelledby="timeline-title"
            >
                <title id="timeline-title">
                    Enrolments and completions per {unit}: {points.reduce((sum, p) => sum + p.enrollments, 0)}{' '}
                    enrolments, {points.reduce((sum, p) => sum + p.completions, 0)} completions.
                </title>
                {[0.25, 0.5, 0.75, 1].map((ratio) => (
                    <line
                        key={ratio}
                        x1={0}
                        x2={width}
                        y1={height - height * ratio}
                        y2={height - height * ratio}
                        className="stroke-border"
                        strokeDasharray="2 4"
                    />
                ))}
                {points.map((point, index) => {
                    const x = index * slot + gap / 2;
                    const enrolled = (point.enrollments / max) * height;
                    const completed = (point.completions / max) * height;
                    const label = format.format(new Date(point.period));
                    return (
                        <g key={point.period}>
                            <rect
                                x={x}
                                y={height - enrolled}
                                width={bar}
                                height={enrolled}
                                rx={2}
                                className="fill-primary"
                            >
                                <title>{`${label}: ${point.enrollments} enrolments`}</title>
                            </rect>
                            <rect
                                x={x + bar}
                                y={height - completed}
                                width={bar}
                                height={completed}
                                rx={2}
                                className="fill-gold"
                            >
                                <title>{`${label}: ${point.completions} completions`}</title>
                            </rect>
                            {index % Math.ceil(points.length / 6) === 0 ? (
                                <text x={x} y={height + 16} className="fill-muted-foreground text-[10px]">
                                    {label}
                                </text>
                            ) : null}
                        </g>
                    );
                })}
            </svg>
            <figcaption className="flex gap-4 text-xs text-muted-foreground">
                <span className="inline-flex items-center gap-1.5">
                    <span aria-hidden="true" className="h-2.5 w-2.5 rounded-sm bg-primary" /> Enrolments (left bar)
                </span>
                <span className="inline-flex items-center gap-1.5">
                    <span aria-hidden="true" className="h-2.5 w-2.5 rounded-sm bg-gold" /> Completions (right bar)
                </span>
            </figcaption>
            <table className="sr-only">
                <caption>Enrolments and completions per {unit}</caption>
                <thead>
                    <tr>
                        <th scope="col">Period</th>
                        <th scope="col">Enrolments</th>
                        <th scope="col">Completions</th>
                    </tr>
                </thead>
                <tbody>
                    {points.map((point) => (
                        <tr key={point.period}>
                            <th scope="row">{format.format(new Date(point.period))}</th>
                            <td>{point.enrollments}</td>
                            <td>{point.completions}</td>
                        </tr>
                    ))}
                </tbody>
            </table>
        </figure>
    );
}
