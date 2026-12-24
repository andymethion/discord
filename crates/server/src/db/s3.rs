use crate::config::Config;
use aws_sdk_s3::{
    config::{Credentials, Region},
    Client,
};

pub fn build_s3_client(config: &Config) -> Option<Client> {
    let (Some(access_key_id), Some(secret_access_key)) =
        (&config.s3_access_key_id, &config.s3_secret_access_key)
    else {
        return None;
    };

    let sdk_config = aws_sdk_s3::config::Builder::new()
        .endpoint_url(config.s3_endpoint.clone())
        .region(Region::new(config.s3_region.clone()))
        .credentials_provider(Credentials::new(
            access_key_id.clone(),
            secret_access_key.clone(),
            None,
            None,
            "environment",
        ))
        .force_path_style(true)
        .build();

    Some(Client::from_conf(sdk_config))
}

pub async fn ensure_bucket(client: &Client, bucket: &str) -> Result<(), aws_sdk_s3::Error> {
    match client.head_bucket().bucket(bucket).send().await {
        Ok(_) => Ok(()),
        Err(_) => {
            client.create_bucket().bucket(bucket).send().await?;
            Ok(())
        }
    }
}
