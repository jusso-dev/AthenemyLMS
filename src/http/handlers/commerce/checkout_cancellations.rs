use laravel::prelude::*;

use crate::actions::commerce::payments;
use crate::http::handlers::commerce::checkouts::retry_url;
use crate::models::{Payment, PaymentStatus, User};

/// The buyer abandons a pending checkout, giving its coupon hold back straight away.
pub async fn store(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    let payment = Payment::query()
        .filter(Payment::id.eq(id) & Payment::user_id.eq(user.id))
        .first()
        .await?
        .or_abort(404)?;
    if payment.status == PaymentStatus::Pending {
        payments::fail(payment.id).await?;
    }

    Ok(Redirect::to(retry_url(&payment).await?))
}
