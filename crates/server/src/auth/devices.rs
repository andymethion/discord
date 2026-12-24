use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct DeviceRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub signing_public_key: String,
    pub encryption_public_key: String,
    #[sqlx(default)]
    pub revoked: bool,
}

pub async fn create_device(
    pool: &PgPool,
    user_id: Uuid,
    name: &str,
    signing_public_key: &str,
    encryption_public_key: &str,
) -> Result<DeviceRecord, sqlx::Error> {
    let mut device = sqlx::query_as::<_, DeviceRecord>(
        "INSERT INTO devices (user_id, name, signing_public_key, encryption_public_key) VALUES ($1, $2, $3, $4) RETURNING id, user_id, name, signing_public_key, encryption_public_key",
    )
    .bind(user_id)
    .bind(name)
    .bind(signing_public_key)
    .bind(encryption_public_key)
    .fetch_one(pool)
    .await?;
    device.revoked = false;
    Ok(device)
}

pub async fn list_devices(pool: &PgPool, user_id: Uuid) -> Result<Vec<DeviceRecord>, sqlx::Error> {
    let rows = sqlx::query_as::<_, DeviceRecord>(
        "SELECT id, user_id, name, signing_public_key, encryption_public_key, revoked_at IS NOT NULL AS revoked FROM devices WHERE user_id = $1 ORDER BY created_at DESC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn revoke_device(
    pool: &PgPool,
    user_id: Uuid,
    device_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let result = sqlx::query(
        "UPDATE devices SET revoked_at = now() WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL",
    )
    .bind(device_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Ok(false);
    }
    sqlx::query(
        "UPDATE sessions SET revoked_at = now() WHERE device_id = $1 AND revoked_at IS NULL",
    )
    .bind(device_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(true)
}
