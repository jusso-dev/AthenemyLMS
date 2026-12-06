import { Form, Link } from '@inertiajs/react';

import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { PageHeader, Table, Td, Th } from '@/components/ui/misc';
import AppLayout from '@/layouts/app-layout';

interface Preference {
    category: string;
    label: string;
    email: boolean;
    in_app: boolean;
}

export default function NotificationPreferences({ preferences }: { preferences: Preference[] }) {
    return (
        <AppLayout title="Notification preferences">
            <PageHeader
                title="Notification preferences"
                description="Choose which automated emails and in-app notifications you receive. Security and billing receipts are always sent."
            />
            <p className="mb-4 text-sm">
                <Link href="/dashboard/notifications" className="text-primary hover:underline">
                    ← Back to notifications
                </Link>
            </p>
            <Card>
                <CardContent className="pt-5">
                    <Form action="/dashboard/notifications/preferences" method="put" options={{ preserveScroll: true }}>
                        {({ processing }) => (
                            <>
                                <Table>
                                    <thead>
                                        <tr>
                                            <Th>Category</Th>
                                            <Th className="text-center">Email</Th>
                                            <Th className="text-center">In-app</Th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {preferences.map((preference) => (
                                            <tr key={preference.category}>
                                                <Td>{preference.label}</Td>
                                                <Td className="text-center">
                                                    <input
                                                        type="checkbox"
                                                        name="email[]"
                                                        value={preference.category}
                                                        defaultChecked={preference.email}
                                                        aria-label={`Email: ${preference.label}`}
                                                        className="h-4 w-4"
                                                    />
                                                </Td>
                                                <Td className="text-center">
                                                    <input
                                                        type="checkbox"
                                                        name="in_app[]"
                                                        value={preference.category}
                                                        defaultChecked={preference.in_app}
                                                        aria-label={`In-app: ${preference.label}`}
                                                        className="h-4 w-4"
                                                    />
                                                </Td>
                                            </tr>
                                        ))}
                                    </tbody>
                                </Table>
                                <Button type="submit" className="mt-4" disabled={processing}>
                                    Save preferences
                                </Button>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>
        </AppLayout>
    );
}
