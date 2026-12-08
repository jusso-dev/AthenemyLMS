use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::messaging::{blocks, conversations, messages, read_receipts, reports};

pub fn routes(route: &mut Router) {
    route.middleware(Authenticate).group(|route| {
        route.get("/dashboard/messages", conversations::index);
        route.post("/dashboard/messages", conversations::store);
        route.get("/dashboard/messages/{conversation}", conversations::show);
        route.delete("/dashboard/messages/{conversation}", conversations::destroy);
        route.post("/dashboard/messages/{conversation}/messages", messages::store);
        route.post("/dashboard/messages/{conversation}/read", read_receipts::store);
        route.post("/dashboard/messages/{conversation}/reports", reports::store);
        route.post("/dashboard/message-blocks", blocks::store);
        route.delete("/dashboard/message-blocks/{user}", blocks::destroy);

        route.get("/dashboard/admin/message-reports", reports::index);
        route.get("/dashboard/admin/message-reports/{message_report}", reports::show);
        route.put("/dashboard/admin/message-reports/{message_report}", reports::update);
    });
}
