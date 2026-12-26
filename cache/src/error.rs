#[cfg(feature = "postgres")]
use crate::CachePayload;

pub type Result<T> = std::result::Result<T, CacheError>;

#[derive(thiserror::Error, Debug)]
pub enum CacheError {
    #[cfg(feature = "postgres")]
    #[error("Error occurred while interacting with DB: {}", with_cause(.0))]
    DatabaseError(#[from] tokio_postgres::Error),

    #[error("Error occurred while serializing json: {0}")]
    JsonError(#[from] serde_json::Error),

    #[error("Got wrong type for column")]
    WrongType(),

    #[cfg(feature = "postgres")]
    #[error("Error sending cache payload to worker: {0}")]
    SendError(#[from] tokio::sync::mpsc::error::SendError<CachePayload>),

    #[cfg(feature = "postgres")]
    #[error("Error receiving response from worker: {0}")]
    RecvError(#[from] tokio::sync::oneshot::error::RecvError),

    #[error("Disconnected from database")]
    Disconnected,
}

impl<T> From<CacheError> for Result<T> {
    fn from(e: CacheError) -> Self {
        Err(e)
    }
}

// tokio-postgres leaves the cause out of its Display output
#[cfg(feature = "postgres")]
fn with_cause(e: &tokio_postgres::Error) -> String {
    match std::error::Error::source(e) {
        Some(cause) => format!("{e}: {cause}"),
        None => e.to_string(),
    }
}

#[cfg(all(test, feature = "postgres"))]
mod tests {
    use super::*;

    #[tokio::test]
    async fn database_error_includes_cause() {
        let err = tokio_postgres::connect("postgres://u@127.0.0.1:1/db", tokio_postgres::NoTls)
            .await
            .err()
            .unwrap();
        let cause = std::error::Error::source(&err).unwrap().to_string();

        assert!(CacheError::from(err).to_string().ends_with(&cause));
    }
}
