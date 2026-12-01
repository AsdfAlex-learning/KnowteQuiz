use crate::errors::AppError;

/// Runs a blocking, fallible task on the blocking thread pool and maps a join
/// failure into a labelled `AppError::Internal`. Collapses the repeated
/// `spawn_blocking(...).await.map_err(...)` tail seen across commands and web handlers.
pub async fn blocking_call<T, F>(label: &str, f: F) -> Result<T, AppError>
where
    F: FnOnce() -> Result<T, AppError> + Send + 'static,
    T: Send + 'static,
{
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| AppError::Internal(format!("{label} task failed: {e}")))?
}
