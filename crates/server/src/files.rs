use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct FileRecord {
    pub id: Uuid,
    pub uploader_id: Uuid,
    pub bucket: String,
    pub object_key: String,
    pub content_type: Option<String>,
    pub size_bytes: Option<i64>,
    pub checksum_sha256: Option<String>,
    pub context_kind: String,
    pub context_id: Uuid,
    pub message_id: Option<Uuid>,
}

pub async fn create_pending_file(
    pool: &PgPool,
    file_id: Uuid,
    uploader_id: Uuid,
    bucket: &str,
    object_key: &str,
    content_type: &str,
    size_bytes: i64,
    context_kind: &str,
    context_id: Uuid,
) -> Result<FileRecord, sqlx::Error> {
    let record = sqlx::query_as::<_, FileRecord>(
        "INSERT INTO files (id, uploader_id, bucket, object_key, content_type, size_bytes, context_kind, context_id) VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id, uploader_id, bucket, object_key, content_type, size_bytes, checksum_sha256, context_kind, context_id, message_id",
    )
    .bind(file_id)
    .bind(uploader_id)
    .bind(bucket)
    .bind(object_key)
    .bind(content_type)
    .bind(size_bytes)
    .bind(context_kind)
    .bind(context_id)
    .fetch_one(pool)
    .await?;
    Ok(record)
}

pub async fn get_file(pool: &PgPool, file_id: Uuid) -> Result<Option<FileRecord>, sqlx::Error> {
    let record = sqlx::query_as::<_, FileRecord>(
        "SELECT id, uploader_id, bucket, object_key, content_type, size_bytes, checksum_sha256, context_kind, context_id, message_id FROM files WHERE id = $1",
    )
    .bind(file_id)
    .fetch_optional(pool)
    .await?;
    Ok(record)
}

pub async fn link_file_to_message(
    pool: &PgPool,
    file_id: Uuid,
    message_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE files SET message_id = $2 WHERE id = $1")
        .bind(file_id)
        .bind(message_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn complete_file(
    pool: &PgPool,
    file_id: Uuid,
    size_bytes: i64,
    content_type: Option<&str>,
    checksum_sha256: Option<&str>,
) -> Result<FileRecord, sqlx::Error> {
    let record = sqlx::query_as::<_, FileRecord>(
        "UPDATE files SET size_bytes = $2, content_type = COALESCE($3, content_type), checksum_sha256 = COALESCE($4, checksum_sha256) WHERE id = $1 RETURNING id, uploader_id, bucket, object_key, content_type, size_bytes, checksum_sha256, context_kind, context_id, message_id",
    )
    .bind(file_id)
    .bind(size_bytes)
    .bind(content_type)
    .bind(checksum_sha256)
    .fetch_one(pool)
    .await?;
    Ok(record)
}
