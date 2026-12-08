import type { CourseCardData } from '@/components/courses/course-card';

export type BlockType =
    | 'hero'
    | 'featured_courses'
    | 'course_catalog'
    | 'rich_text'
    | 'image'
    | 'image_text'
    | 'faq'
    | 'cta'
    | 'testimonials'
    | 'login_signup';

export interface PortalLink {
    label: string;
    href: string;
}

export interface PortalTheme {
    logo_url: string | null;
    primary_color: string;
    accent_color: string;
    font_family: string;
    button_style: string;
    theme_mode: string;
    nav_links: PortalLink[];
    footer_links: PortalLink[];
}

export interface BlockConfig {
    eyebrow?: string;
    heading?: string;
    body?: string;
    cta_label?: string;
    cta_href?: string;
    course_limit?: number;
    image_url?: string;
    image_alt?: string;
    image_side?: 'left' | 'right';
    caption?: string;
    items?: Record<string, string>[];
}

export interface PortalBlock {
    id: number;
    type: BlockType;
    config: BlockConfig;
}

export interface PortalOrganization {
    id: number;
    name: string;
    slug: string;
    support_email: string | null;
}

export type PortalCourse = CourseCardData;

export const blockLabels: Record<BlockType, string> = {
    hero: 'Hero',
    featured_courses: 'Featured courses',
    course_catalog: 'Course catalogue',
    rich_text: 'Rich text',
    image: 'Image',
    image_text: 'Image and text',
    faq: 'FAQ',
    cta: 'Call to action',
    testimonials: 'Testimonials',
    login_signup: 'Login and signup',
};
