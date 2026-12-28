use crate::domain::models::Message;

pub async fn create_message(pool: &PgPool, conversation_id: Uuid, sender_id: Uuid, recipient_id: Uuid, content: String) -> anyhow::Result<Message> {
    let now = chrono::Utc::now();
    let id = Uuid::new_v4();
    
    let row = sqlx::query(
        r#"
        INSERT INTO messages (id, conversation_id, sender_id, recipient_id, content, is_read, created_at, updated_at)
        VALUES ($1, $2, $3, $4, $5, FALSE, $6, $6)
        RETURNING *
        "#,
    )
    .bind(&id)
    .bind(&conversation_id)
    .bind(&sender_id)
    .bind(&recipient_id)
    .bind(&content)
    .bind(&now)
    .fetch_one(pool)
    .await?;
    
    Ok(Message {
        id,
        conversation_id,
        sender_id,
        recipient_id,
        content,
        is_read: false,
        created_at: now,
        updated_at: now,
    })
}

pub async fn find_messages(pool: &PgPool, conversation_id: Uuid, limit: i64) -> anyhow::Result<Vec<Message>> {
    let rows = sqlx::query(
        r#"
        SELECT * FROM messages WHERE conversation_id = $1 ORDER BY created_at DESC LIMIT $2
        "#,
    )
    .bind(conversation_id)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    
    Ok(rows.into_iter().map(|r| Message {
        id: r.get("id"),
        conversation_id: r.get("conversation_id"),
        sender_id: r.get("sender_id"),
        recipient_id: r.get("recipient_id"),
        content: r.get("content"),
        is_read: r.get("is_read"),
        created_at: r.get("created_at"),
        updated_at: r.get("updated_at"),
    }).collect())
}