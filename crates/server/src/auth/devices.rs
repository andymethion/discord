use sqlx::PgPool;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum DeviceError {
    #[error("device not found")]
    NotFound,
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct KeyPackageRecord {
    pub id: Uuid,
    pub device_id: Uuid,
    pub key_package: Vec<u8>,
    pub hash_ref: Vec<u8>,
}

pub async fn store_key_package(
    pool: &PgPool,
    user_id: Uuid,
    device_id: Uuid,
    key_package: &[u8],
    hash_ref: &[u8],
) -> Result<KeyPackageRecord, DeviceError> {
    let owned: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM devices WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL)",
    )
    .bind(device_id)
    .bind(user_id)
    .fetch_one(pool)
    .await?;
    if !owned {
        return Err(DeviceError::NotFound);
    }

    let record = sqlx::query_as::<_, KeyPackageRecord>(
        "INSERT INTO device_key_packages (device_id, key_package, hash_ref) VALUES ($1, $2, $3) RETURNING id, device_id, key_package, hash_ref",
    )
    .bind(device_id)
    .bind(key_package)
    .bind(hash_ref)
    .fetch_one(pool)
    .await?;
    Ok(record)
}

pub async fn fetch_next_key_package(
    pool: &PgPool,
    device_id: Uuid,
) -> Result<Option<KeyPackageRecord>, DeviceError> {
    let record = sqlx::query_as::<_, KeyPackageRecord>(
        "WITH next_package AS (SELECT id FROM device_key_packages WHERE device_id = $1 AND used_at IS NULL ORDER BY created_at FOR UPDATE SKIP LOCKED LIMIT 1) UPDATE device_key_packages SET used_at = now() WHERE id = (SELECT id FROM next_package) RETURNING id, device_id, key_package, hash_ref",
    )
    .bind(device_id)
    .fetch_optional(pool)
    .await?;
    Ok(record)
}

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
