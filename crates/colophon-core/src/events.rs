use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", content = "data")]
pub enum ServerEvent {
    #[serde(rename = "comment_created")]
    CommentCreated {
        id: String,
        post_id: String,
        author_name: String,
        content: String,
        status: String,
        created_at: String,
    },
    #[serde(rename = "comment_approved")]
    CommentApproved {
        id: String,
        post_id: String,
        author_name: String,
        content: String,
        created_at: String,
    },
    #[serde(rename = "comment_deleted")]
    CommentDeleted { id: String },
}
