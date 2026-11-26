//! Run blocking work (decoding, encoding, dialogs, disk) off the IPC thread.

pub async fn blocking<T, F>(f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| "The task was interrupted.".to_string())?
}
