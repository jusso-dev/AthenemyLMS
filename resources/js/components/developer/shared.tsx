import { router, usePage } from '@inertiajs/react';
import { Check, Copy, KeyRound } from 'lucide-react';
import { useState } from 'react';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Label, Select } from '@/components/ui/form';

export interface ManagedOrganization {
    id: number;
    name: string;
    slug: string;
}

interface Secret {
    kind: 'api_key' | 'signing_secret';
    name: string;
    value: string;
}

/** A secret flashed once after creation, with a copy button. It is gone after the next visit. */
export function SecretReveal() {
    const flash = usePage().flash as { secret?: Secret } | undefined;
    const secret = flash?.secret;
    const [copied, setCopied] = useState(false);

    if (!secret || typeof secret.value !== 'string') return null;

    const label = secret.kind === 'api_key' ? 'Your new API key' : 'Webhook signing secret';

    return (
        <div role="alert" className="mb-6 rounded-lg border border-gold/60 bg-accent p-4 text-accent-foreground">
            <div className="flex items-center gap-2 font-semibold">
                <KeyRound className="h-4 w-4" aria-hidden="true" /> {label} — {secret.name}
            </div>
            <p className="mt-1 text-sm">
                Copy it now and store it securely. For your protection it will not be shown again.
            </p>
            <div className="mt-3 flex flex-col gap-2 sm:flex-row sm:items-center">
                <code
                    className="flex-1 overflow-x-auto rounded-md bg-card px-3 py-2 font-mono text-sm break-all text-foreground"
                    aria-label={label}
                >
                    {secret.value}
                </code>
                <Button
                    variant="outline"
                    size="sm"
                    onClick={() => {
                        void navigator.clipboard?.writeText(secret.value);
                        setCopied(true);
                    }}
                >
                    {copied ? (
                        <Check className="h-4 w-4" aria-hidden="true" />
                    ) : (
                        <Copy className="h-4 w-4" aria-hidden="true" />
                    )}
                    {copied ? 'Copied' : 'Copy'}
                </Button>
            </div>
        </div>
    );
}

export function OrganizationSwitcher({
    organization,
    organizations,
    path,
}: {
    organization: ManagedOrganization;
    organizations: ManagedOrganization[];
    path: string;
}) {
    if (organizations.length < 2) return null;

    return (
        <div className="flex items-center gap-2">
            <Label htmlFor="organization-switcher" className="text-muted-foreground">
                Organisation
            </Label>
            <Select
                id="organization-switcher"
                value={organization.id}
                className="w-56"
                onChange={(event) => router.get(path, { organization: event.target.value }, { preserveScroll: true })}
            >
                {organizations.map((item) => (
                    <option key={item.id} value={item.id}>
                        {item.name}
                    </option>
                ))}
            </Select>
        </div>
    );
}

const statusVariants: Record<string, 'success' | 'warning' | 'destructive' | 'secondary' | 'default'> = {
    delivered: 'success',
    succeeded: 'success',
    sent: 'success',
    pending: 'secondary',
    sending: 'default',
    running: 'default',
    retrying: 'warning',
    skipped: 'secondary',
    failed: 'destructive',
};

/** Status text is always shown, so state never relies on colour alone. */
export function StatusBadge({ status }: { status: string }) {
    return <Badge variant={statusVariants[status] ?? 'outline'}>{status}</Badge>;
}
