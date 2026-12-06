import { useState } from 'react';

import { Input } from '@/components/ui/form';

import type { Choice } from './types';

/** Converts a `datetime-local` value to an ISO timestamp for the server. */
export const toIso = (value: FormDataEntryValue | null) =>
    typeof value === 'string' && value ? new Date(value).toISOString() : null;

/** A filterable checkbox list that submits `name[]` for each chosen competency. */
export function CompetencyPicker({
    choices,
    selected = [],
    name = 'competency_ids[]',
    legend = 'Competencies',
}: {
    choices: Choice[];
    selected?: number[];
    name?: string;
    legend?: string;
}) {
    const [filter, setFilter] = useState('');
    const [chosen, setChosen] = useState<number[]>(selected);
    const visible = choices.filter((choice) => choice.label.toLowerCase().includes(filter.toLowerCase()));

    return (
        <fieldset className="grid gap-2">
            <legend className="mb-1 text-sm font-medium">
                {legend} <span className="font-normal text-muted-foreground">({chosen.length} chosen)</span>
            </legend>
            <Input
                type="search"
                placeholder="Filter competencies"
                aria-label={`Filter ${legend.toLowerCase()}`}
                value={filter}
                onChange={(event) => setFilter(event.target.value)}
            />
            <div className="grid max-h-56 gap-1 overflow-y-auto rounded-md border p-2">
                {choices.length === 0 ? (
                    <p className="text-sm text-muted-foreground">Create a competency framework first.</p>
                ) : null}
                {visible.map((choice) => (
                    <label key={choice.id} className="flex items-center gap-2 text-sm">
                        <input
                            type="checkbox"
                            name={name}
                            value={choice.id}
                            checked={chosen.includes(choice.id)}
                            onChange={(event) =>
                                setChosen((current) =>
                                    event.target.checked
                                        ? [...current, choice.id]
                                        : current.filter((id) => id !== choice.id),
                                )
                            }
                        />
                        {choice.label}
                    </label>
                ))}
            </div>
            {chosen
                .filter((id) => !visible.some((choice) => choice.id === id))
                .map((id) => (
                    <input key={id} type="hidden" name={name} value={id} />
                ))}
        </fieldset>
    );
}
