use crate::domain::models::{Conversation, ConversationParticipant};
use sqlx::PgPool;

pub async fn create_conversation(pool: &PgPool, subject: Option<String>) -> anyhow::Result<Conversation> {
    let now = chrono::Utc::now();
    let id = Uuid::new_v4();
    
    let row = sqlx::query(
        r#"
        INSERT INTO conversations (id, subject, is_active, last_message_at, created_at, updated_at)
        VALUES ($1, $2, TRUE, NULL, $3, $3)
        RETURNING *
        "#,
    )
    .bind(&id)
    .bind(&subject)
    .bind(&now)
    .fetch_one(pool)
    .await?;
    
    Ok(Conversation {
        id,
        subject,
        is_active: true,
        last_message_at: None,
        created_at: now,
        updated_at: now,
    })
}

pub async fn find_conversations_by_user(pool: &PgPool, user_id: Uuid) -> anyhow::Result<Vec<Conversation>> {
    let rows = sqlx::query(
        r#"
        SELECT DISTINCT c.* FROM conversations c
        JOIN conversation_participants cp ON c.id = cp.conversation_id
        WHERE cp.user_id = $1 AND c.is_active = TRUE
        ORDER BY c.last_message_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    
    Ok(rows.into_iter().map(|r| Conversation {
        id: r.get("id"),
        subject: r.get("subject"),
        is_active: r.get("is_active"),
        last_message_at: r.get("last_message_at"),
        created_at: r.get("created_at"),
        updated_at: r.get("updated_at"),
    }).collect())
}