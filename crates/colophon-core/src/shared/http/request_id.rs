use tokio::task_local;

pub const CLIENT_REQUEST_ID_HEADER: &str = "x-client-request-id";
pub const RESPONSE_REQUEST_ID_HEADER: &str = "x-request-id";

task_local! {
    pub static CURRENT_REQUEST_ID: String;
}

#[must_use]
pub fn generate_request_id() -> String {
    format!("srv_{}", uuid::Uuid::new_v4())
}

pub fn current_request_id() -> Option<String> {
    CURRENT_REQUEST_ID.try_with(Clone::clone).ok()
}

pub fn current_or_generate_request_id() -> String {
    current_request_id().unwrap_or_else(generate_request_id)
}
