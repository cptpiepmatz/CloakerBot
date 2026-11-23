use std::path::Path;

use derive_more::Deref;
use infra::data::InitDatabaseError;
use twilight_model::id::Id;

#[derive(Debug, Deref)]
pub struct Database(pub infra::data::Database);

impl Database {
    pub async fn init(path: impl AsRef<Path>) -> Result<Self, InitDatabaseError> {
        let path = path.as_ref();
        let backup_path = path.with_file_name("backup").join("cloaker.sqlite");
        infra::data::Database::init(path, backup_path, &sqlx::migrate!()).await.map(Self)
    }
}

pub(super) fn discord_id<M>(value: String) -> Result<Id<M>, sqlx::Error> {
    value.parse().map_err(|error| sqlx::Error::Decode(Box::new(error)))
}

pub(super) fn decode_error(message: &'static str) -> sqlx::Error {
    sqlx::Error::Decode(Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, message)))
}
