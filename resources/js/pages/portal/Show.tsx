import { PortalBlockView } from '@/components/portal/portal-blocks';
import { PortalFrame } from '@/components/portal/portal-frame';
import type { PortalBlock, PortalCourse, PortalOrganization, PortalTheme } from '@/components/portal/types';

interface Props {
    organization: PortalOrganization;
    theme: PortalTheme;
    page: { title: string; seo_title: string | null; seo_description: string | null; blocks: PortalBlock[] };
    courses: PortalCourse[];
    signed_in: boolean;
    catalog_visible: boolean;
    preview: boolean;
}

export default function PortalShow({ organization, theme, page, courses, signed_in, catalog_visible, preview }: Props) {
    const ctx = { organization, courses, signedIn: signed_in, catalogVisible: catalog_visible, preview };

    return (
        <PortalFrame
            organization={organization}
            theme={theme}
            title={page.seo_title ?? page.title}
            description={page.seo_description}
            signedIn={signed_in}
            banner={
                preview ? (
                    <div
                        role="status"
                        className="bg-amber-400 px-4 py-2 text-center text-sm font-medium text-amber-950"
                    >
                        Draft preview — learners can't see these changes until you publish.
                    </div>
                ) : null
            }
        >
            {page.blocks.length === 0 ? (
                <div className="mx-auto max-w-6xl px-4 py-24 text-center text-muted-foreground sm:px-6">
                    This page doesn't have any content yet.
                </div>
            ) : (
                page.blocks.map((block) => <PortalBlockView key={block.id} block={block} ctx={ctx} />)
            )}
        </PortalFrame>
    );
}
