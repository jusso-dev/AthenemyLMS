use laravel::mail::Mailable;
use serde::Serialize;

use crate::actions::commerce::checkout::Product;
use crate::models::{Course, Payment, User};

#[derive(Serialize)]
pub struct ReceiptLine {
    pub title: String,
    pub url: String,
}

#[derive(Mailable)]
#[mail(subject = "Your receipt for {product}", view = "mail.purchase-receipt")]
pub struct PurchaseReceipt {
    pub payment_id: i64,
    pub name: String,
    pub product: String,
    pub courses: Vec<ReceiptLine>,
    pub subtotal: String,
    pub discount: Option<String>,
    pub total: String,
    pub billing_url: String,
}

impl PurchaseReceipt {
    pub fn new(payment: &Payment, user: &User, product: &Product, courses: &[Course]) -> Self {
        let app_url = laravel::config().app.url.trim_end_matches('/').to_owned();

        Self {
            payment_id: payment.id,
            name: user.name.clone(),
            product: product.title().to_owned(),
            courses: courses
                .iter()
                .map(|course| ReceiptLine {
                    title: course.title.clone(),
                    url: format!("{app_url}/learn/{}", course.slug),
                })
                .collect(),
            subtotal: money(payment.amount_cents + payment.discount_cents, &payment.currency),
            discount: (payment.discount_cents > 0).then(|| money(payment.discount_cents, &payment.currency)),
            total: money(payment.amount_cents, &payment.currency),
            billing_url: format!("{app_url}/dashboard/billing"),
        }
    }
}

pub fn money(cents: i32, currency: &str) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let cents = cents.unsigned_abs();

    format!("{sign}{} {}.{:02}", currency.to_uppercase(), cents / 100, cents % 100)
}
