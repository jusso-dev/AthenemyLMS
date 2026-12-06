import { Plus, Trash2 } from 'lucide-react';

import { Button } from '@/components/ui/button';
import { Checkbox, Input, Select } from '@/components/ui/form';
import { cn } from '@/lib/utils';

export interface ModuleOption {
    id: number;
    title: string;
    kind: string;
    section: string;
    graded: boolean;
}

export interface NamedOption {
    id: number;
    name: string;
}

export type Condition =
    | { type: 'date'; direction: 'from' | 'until'; at: string }
    | { type: 'completion'; module_id: number; need: 'complete' | 'complete_pass' | 'complete_fail' | 'incomplete' }
    | { type: 'grade'; module_id: number; min: number | null; max: number | null }
    | { type: 'group'; group_id: number | null }
    | { type: 'grouping'; grouping_id: number }
    | {
          type: 'profile';
          field: 'email' | 'name' | 'timezone';
          operator: 'is' | 'contains' | 'starts_with' | 'ends_with' | 'is_empty' | 'not_empty';
          value: string;
      }
    | ({ type: 'set' } & Restriction);

export interface Restriction {
    op: 'and' | 'or';
    show: boolean;
    conditions: Condition[];
}

export const emptyRestriction: Restriction = { op: 'and', show: true, conditions: [] };

interface Options {
    modules: ModuleOption[];
    groups: NamedOption[];
    groupings: NamedOption[];
}

function toLocalInput(value: string) {
    if (!value) return '';
    const date = new Date(value);
    const offset = date.getTimezoneOffset() * 60_000;
    return new Date(date.getTime() - offset).toISOString().slice(0, 16);
}

function toIso(local: string) {
    return local ? new Date(local).toISOString().replace(/\.\d{3}Z$/, 'Z') : '';
}

function blank(type: Condition['type'], options: Options): Condition {
    switch (type) {
        case 'date':
            return { type: 'date', direction: 'from', at: new Date(Date.now() + 86_400_000).toISOString() };
        case 'completion':
            return { type: 'completion', module_id: options.modules[0]?.id ?? 0, need: 'complete' };
        case 'grade':
            return {
                type: 'grade',
                module_id: options.modules.find((module) => module.graded)?.id ?? 0,
                min: 50,
                max: null,
            };
        case 'group':
            return { type: 'group', group_id: options.groups[0]?.id ?? null };
        case 'grouping':
            return { type: 'grouping', grouping_id: options.groupings[0]?.id ?? 0 };
        case 'profile':
            return { type: 'profile', field: 'email', operator: 'ends_with', value: '' };
        case 'set':
            return { type: 'set', op: 'or', show: true, conditions: [] };
    }
}

/**
 * Builds a restrict-access rule as nested AND/OR sets. It only shapes the JSON; the server
 * validates every reference and enforces the rule on each learner request.
 */
export function RestrictionBuilder({
    value,
    onChange,
    options,
    label = 'Access restrictions',
    depth = 0,
}: {
    value: Restriction;
    onChange: (next: Restriction) => void;
    options: Options;
    label?: string;
    depth?: number;
}) {
    const update = (index: number, condition: Condition) =>
        onChange({ ...value, conditions: value.conditions.map((item, at) => (at === index ? condition : item)) });
    const remove = (index: number) =>
        onChange({ ...value, conditions: value.conditions.filter((_, at) => at !== index) });
    const add = (type: Condition['type']) =>
        onChange({ ...value, conditions: [...value.conditions, blank(type, options)] });

    const kinds: { type: Condition['type']; label: string; disabled?: boolean }[] = [
        { type: 'completion', label: 'Activity completion', disabled: options.modules.length === 0 },
        { type: 'date', label: 'Date' },
        { type: 'grade', label: 'Grade', disabled: !options.modules.some((module) => module.graded) },
        { type: 'group', label: 'Group' },
        { type: 'grouping', label: 'Grouping', disabled: options.groupings.length === 0 },
        { type: 'profile', label: 'User profile' },
        ...(depth < 3 ? [{ type: 'set' as const, label: 'Restriction set' }] : []),
    ];

    return (
        <fieldset className={cn('grid gap-3 rounded-md border p-3', depth > 0 && 'bg-muted/40')}>
            <legend className="px-1 text-sm font-medium">{label}</legend>
            {value.conditions.length > 1 ? (
                <label className="flex flex-wrap items-center gap-2 text-sm">
                    Learners must meet
                    <Select
                        className="h-8 w-auto"
                        value={value.op}
                        onChange={(event) => onChange({ ...value, op: event.target.value as 'and' | 'or' })}
                        aria-label={`${label}: combine conditions`}
                    >
                        <option value="and">all</option>
                        <option value="or">any</option>
                    </Select>
                    of the following
                </label>
            ) : null}

            {value.conditions.length === 0 ? (
                <p className="text-sm text-muted-foreground">
                    {depth === 0 ? 'Open to everyone in the course.' : 'Empty set — add a condition.'}
                </p>
            ) : (
                <ol className="grid gap-2">
                    {value.conditions.map((condition, index) => (
                        <li key={index} className="flex items-start gap-2">
                            <div className="min-w-0 flex-1">
                                <ConditionEditor
                                    condition={condition}
                                    onChange={(next) => update(index, next)}
                                    options={options}
                                    depth={depth}
                                    index={index}
                                />
                            </div>
                            <Button
                                size="icon"
                                variant="ghost"
                                className="h-8 w-8 text-destructive"
                                aria-label={`Remove condition ${index + 1}`}
                                onClick={() => remove(index)}
                            >
                                <Trash2 className="h-4 w-4" />
                            </Button>
                        </li>
                    ))}
                </ol>
            )}

            <div className="flex flex-wrap items-center gap-2">
                <Select
                    className="h-8 w-auto"
                    aria-label={`${label}: condition type to add`}
                    value=""
                    onChange={(event) => {
                        if (event.target.value) add(event.target.value as Condition['type']);
                    }}
                >
                    <option value="">Add condition…</option>
                    {kinds.map((kind) => (
                        <option key={kind.type} value={kind.type} disabled={kind.disabled}>
                            {kind.label}
                        </option>
                    ))}
                </Select>
                <Plus className="h-4 w-4 text-muted-foreground" aria-hidden="true" />
            </div>

            {depth === 0 && value.conditions.length > 0 ? (
                <Checkbox
                    checked={value.show}
                    onChange={(event) => onChange({ ...value, show: event.target.checked })}
                    label="Show it greyed out with the reason when learners don't meet these rules (otherwise hide it)"
                />
            ) : null}
        </fieldset>
    );
}

function ConditionEditor({
    condition,
    onChange,
    options,
    depth,
    index,
}: {
    condition: Condition;
    onChange: (next: Condition) => void;
    options: Options;
    depth: number;
    index: number;
}) {
    const label = (text: string) => `Condition ${index + 1}: ${text}`;
    const moduleSelect = (value: number, graded: boolean, set: (id: number) => void) => (
        <Select
            className="h-8"
            value={value}
            onChange={(event) => set(Number(event.target.value))}
            aria-label={label('activity')}
        >
            {options.modules
                .filter((module) => !graded || module.graded)
                .map((module) => (
                    <option key={module.id} value={module.id}>
                        {module.title} ({module.section})
                    </option>
                ))}
        </Select>
    );

    switch (condition.type) {
        case 'completion':
            return (
                <div className="grid gap-2 sm:grid-cols-[1fr_12rem]">
                    {moduleSelect(condition.module_id, false, (module_id) => onChange({ ...condition, module_id }))}
                    <Select
                        className="h-8"
                        value={condition.need}
                        onChange={(event) =>
                            onChange({ ...condition, need: event.target.value as typeof condition.need })
                        }
                        aria-label={label('requirement')}
                    >
                        <option value="complete">must be complete</option>
                        <option value="complete_pass">must be passed</option>
                        <option value="complete_fail">must be failed</option>
                        <option value="incomplete">must not be complete</option>
                    </Select>
                </div>
            );
        case 'date':
            return (
                <div className="grid gap-2 sm:grid-cols-[8rem_1fr]">
                    <Select
                        className="h-8"
                        value={condition.direction}
                        onChange={(event) =>
                            onChange({ ...condition, direction: event.target.value as 'from' | 'until' })
                        }
                        aria-label={label('date direction')}
                    >
                        <option value="from">from</option>
                        <option value="until">until</option>
                    </Select>
                    <Input
                        className="h-8"
                        type="datetime-local"
                        value={toLocalInput(condition.at)}
                        onChange={(event) => onChange({ ...condition, at: toIso(event.target.value) })}
                        aria-label={label('date')}
                    />
                </div>
            );
        case 'grade':
            return (
                <div className="grid gap-2 sm:grid-cols-[1fr_6rem_6rem]">
                    {moduleSelect(condition.module_id, true, (module_id) => onChange({ ...condition, module_id }))}
                    <Input
                        className="h-8"
                        type="number"
                        min={0}
                        max={100}
                        placeholder="min %"
                        value={condition.min ?? ''}
                        onChange={(event) =>
                            onChange({
                                ...condition,
                                min: event.target.value === '' ? null : Number(event.target.value),
                            })
                        }
                        aria-label={label('minimum grade %')}
                    />
                    <Input
                        className="h-8"
                        type="number"
                        min={0}
                        max={100}
                        placeholder="below %"
                        value={condition.max ?? ''}
                        onChange={(event) =>
                            onChange({
                                ...condition,
                                max: event.target.value === '' ? null : Number(event.target.value),
                            })
                        }
                        aria-label={label('grade below %')}
                    />
                </div>
            );
        case 'group':
            return (
                <Select
                    className="h-8"
                    value={condition.group_id ?? ''}
                    onChange={(event) =>
                        onChange({ ...condition, group_id: event.target.value ? Number(event.target.value) : null })
                    }
                    aria-label={label('group')}
                >
                    <option value="">Member of any group</option>
                    {options.groups.map((group) => (
                        <option key={group.id} value={group.id}>
                            Member of {group.name}
                        </option>
                    ))}
                </Select>
            );
        case 'grouping':
            return (
                <Select
                    className="h-8"
                    value={condition.grouping_id}
                    onChange={(event) => onChange({ ...condition, grouping_id: Number(event.target.value) })}
                    aria-label={label('grouping')}
                >
                    {options.groupings.map((grouping) => (
                        <option key={grouping.id} value={grouping.id}>
                            Member of a group in {grouping.name}
                        </option>
                    ))}
                </Select>
            );
        case 'profile':
            return (
                <div className="grid gap-2 sm:grid-cols-[8rem_9rem_1fr]">
                    <Select
                        className="h-8"
                        value={condition.field}
                        onChange={(event) =>
                            onChange({ ...condition, field: event.target.value as typeof condition.field })
                        }
                        aria-label={label('profile field')}
                    >
                        <option value="email">Email</option>
                        <option value="name">Name</option>
                        <option value="timezone">Timezone</option>
                    </Select>
                    <Select
                        className="h-8"
                        value={condition.operator}
                        onChange={(event) =>
                            onChange({ ...condition, operator: event.target.value as typeof condition.operator })
                        }
                        aria-label={label('comparison')}
                    >
                        <option value="is">is</option>
                        <option value="contains">contains</option>
                        <option value="starts_with">starts with</option>
                        <option value="ends_with">ends with</option>
                        <option value="is_empty">is empty</option>
                        <option value="not_empty">is not empty</option>
                    </Select>
                    <Input
                        className="h-8"
                        value={condition.value}
                        onChange={(event) => onChange({ ...condition, value: event.target.value })}
                        disabled={condition.operator === 'is_empty' || condition.operator === 'not_empty'}
                        aria-label={label('value')}
                        placeholder="@example.com"
                    />
                </div>
            );
        case 'set':
            return (
                <RestrictionBuilder
                    value={condition}
                    onChange={(next) => onChange({ ...next, type: 'set' })}
                    options={options}
                    depth={depth + 1}
                    label={`Set ${index + 1}`}
                />
            );
    }
}

export function serializeRestriction(value: Restriction) {
    return value.conditions.length ? JSON.stringify(value) : '';
}
