import { BriefcaseBusiness, Check, Copy, Download, Share2 } from 'lucide-react';
import { useState } from 'react';

import { Button } from '@/components/ui/button';

import type { AwardSummary } from './types';

function linkedInUrl(award: AwardSummary) {
    const issued = new Date(award.issued_at);
    const params = new URLSearchParams({
        startTask: 'CERTIFICATION_NAME',
        name: award.badge_name,
        organizationName: award.issuer,
        issueYear: String(issued.getFullYear()),
        issueMonth: String(issued.getMonth() + 1),
        certUrl: award.public_url,
        certId: award.uuid,
    });
    if (award.expires_at) {
        const expires = new Date(award.expires_at);
        params.set('expirationYear', String(expires.getFullYear()));
        params.set('expirationMonth', String(expires.getMonth() + 1));
    }
    return `https://www.linkedin.com/profile/add?${params.toString()}`;
}

/** Copy, download, and share actions for one of the learner's badges. */
export function SharePanel({ award }: { award: AwardSummary }) {
    const [copied, setCopied] = useState(false);
    const canShare = typeof navigator !== 'undefined' && 'share' in navigator;

    const copy = async () => {
        await navigator.clipboard.writeText(award.public_url);
        setCopied(true);
        setTimeout(() => setCopied(false), 2000);
    };

    if (award.state === 'revoked') {
        return <p className="text-sm text-muted-foreground">This badge was revoked and can't be shared.</p>;
    }

    return (
        <div className="grid gap-3">
            <label htmlFor={`share-${award.uuid}`} className="text-sm font-medium">
                Public verification link
            </label>
            <div className="flex gap-2">
                <input
                    id={`share-${award.uuid}`}
                    readOnly
                    value={award.public_url}
                    className="h-9 min-w-0 flex-1 rounded-md border bg-muted/40 px-3 font-mono text-xs"
                    onFocus={(event) => event.currentTarget.select()}
                />
                <Button variant="outline" size="sm" onClick={copy}>
                    {copied ? (
                        <Check className="h-4 w-4" aria-hidden="true" />
                    ) : (
                        <Copy className="h-4 w-4" aria-hidden="true" />
                    )}
                    {copied ? 'Copied' : 'Copy'}
                </Button>
            </div>
            <div className="flex flex-wrap gap-2">
                <a
                    href={`${award.public_url}/image`}
                    className="inline-flex h-9 items-center gap-2 rounded-md border px-3 text-sm font-medium hover:bg-muted"
                >
                    <Download className="h-4 w-4" aria-hidden="true" /> Download baked badge
                </a>
                <a
                    href={linkedInUrl(award)}
                    target="_blank"
                    rel="noreferrer"
                    className="inline-flex h-9 items-center gap-2 rounded-md border px-3 text-sm font-medium hover:bg-muted"
                >
                    <BriefcaseBusiness className="h-4 w-4" aria-hidden="true" /> Add to LinkedIn
                </a>
                <a
                    href={`${award.public_url}/credential`}
                    className="inline-flex h-9 items-center gap-2 rounded-md border px-3 text-sm font-medium hover:bg-muted"
                >
                    Open Badges 3.0 JSON
                </a>
                {canShare ? (
                    <Button
                        variant="outline"
                        size="sm"
                        onClick={() =>
                            navigator.share({
                                title: award.badge_name,
                                text: `I earned ${award.badge_name}`,
                                url: award.public_url,
                            })
                        }
                    >
                        <Share2 className="h-4 w-4" aria-hidden="true" /> Share
                    </Button>
                ) : null}
            </div>
            <p className="text-xs text-muted-foreground">
                The downloaded image carries your badge's Open Badges assertion, so you can upload it to any backpack.
            </p>
        </div>
    );
}
