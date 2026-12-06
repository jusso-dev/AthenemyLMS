# Default Course Library

Athenemy ships with editable starter courses so new organizations do not start from a blank catalogue.

## Available Templates

Template definitions live in `database/seeders/authoring_templates.json` and are upserted by the `course_templates` seeder. Bump a template's `version` when its content changes so adopted courses offer the template reset flow.

### Security Awareness track

Fourteen modules under the `Security Awareness` category (the library's category filter shows the whole track):

- Cyber Security Awareness Essentials (start here)
- Phishing, Smishing and Quishing
- Deepfakes, CEO Fraud and Business Email Compromise
- Passkeys, MFA and Password Managers
- Ransomware, Malware and Safe Reporting
- Using Generative AI Safely at Work
- Secure Remote and Hybrid Working
- Mobile Device and App Security
- Cloud File Sharing and SaaS Safety
- Data Privacy and Confidential Information
- Physical Security and Tailgating
- Understanding Insider Risk
- Supplier, Invoice and Payment Fraud
- Incident Response for Everyone

Each module has 4–5 Markdown lessons (headings, scenarios, red-flag checklists, steps and a recap) and a 6–7 question scenario-based knowledge check. Questions may carry an `explanation`, which is copied to the assessment question and shown to learners as feedback.

### Policy

- Acceptable Internet and Email Usage

The content is intentionally neutral and practical. It is not legal advice. Templates include placeholders such as `[Insert your reporting channel]` so admins can adapt training to local policies before publishing.

## Enabling Templates

Admins can enable templates in two places:

- `/onboarding/organization`: choose starter courses while creating an organization.
- `/dashboard/courses/library`: browse, search, preview outlines, and enable an editable copy later.

Enabling a template creates a normal organization-owned `Course` record with:

- `sourceTemplateId`
- `sourceTemplateVersion`
- `templateCategory`
- sections and lessons
- a default assessment
- certificate defaults
- required/recommended metadata
- auto-enrollment settings

Template courses are editable copies. Admins and instructors can change wording, lessons, assessments, prices, publishing state, and certificates like any other course.

## Auto-Enrollment

Template enablement supports:

- required-for-members state
- auto-enroll current members
- auto-enroll future members

Future-member enrollment is applied when an invitation is accepted. Archived courses disable future auto-enrollment so removed training does not keep assigning learners.

## Template Updates

Template updates do not overwrite organization content. A future reset/update workflow should require explicit admin confirmation and show what local customizations would change.
