//! Shared client SDK connecting Worklens desktop apps, AuroraTerm, and widgets
//! to the local `worklens-runtime` Unix socket service (`service.sock`).

pub mod operations;

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use serde::de::DeserializeOwned;
use serde_json::Value;
use thiserror::Error;
use tokio::runtime::Runtime;
pub use worklens_core::{
    FileChangeEvent, FileChangeKind, Operation, PROTOCOL_VERSION, Request, Response,
};
pub use worklens_runtime::watcher::FileWatcher;

/// Typed errors returned by the Worklens IPC client SDK.
#[derive(Debug, Error)]
pub enum ClientError {
    #[error("runtime initialization failed: {0}")]
    RuntimeInit(String),
    #[error("service transport error: {0}")]
    Transport(#[from] worklens_runtime::Error),
    #[error("service returned error: {0}")]
    Service(String),
    #[error("failed to decode service response: {0}")]
    Decode(#[from] serde_json::Error),
    #[error("invalid path: {0}")]
    Path(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, ClientError>;

/// Checks whether this binary was spawned as the shared local daemon (`<exe> serve`).
///
/// Returns `Some(exit_code)` if the caller should exit immediately instead of starting UI.
#[must_use]
pub fn maybe_run_service_from_args() -> Option<i32> {
    if std::env::args().nth(1).as_deref() != Some("serve") {
        return None;
    }
    match Runtime::new() {
        Ok(runtime) => match runtime.block_on(worklens_runtime::transport::serve()) {
            Ok(()) => Some(0),
            Err(error) => {
                eprintln!("worklens service error: {error}");
                Some(1)
            }
        },
        Err(error) => {
            eprintln!("tokio initialization failed: {error}");
            Some(1)
        }
    }
}

/// Validates that `relative` remains strictly confined inside `repository`.
pub fn confine_source_path(repository: &Path, relative: &str) -> Result<PathBuf> {
    let root = repository
        .canonicalize()
        .map_err(|error| ClientError::Path(format!("{}: {error}", repository.display())))?;
    worklens_runtime::paths::confined(&root, relative).map_err(ClientError::from)
}

/// Shared client handle backed by a process-wide multi-threaded Tokio runtime.
#[derive(Clone)]
pub struct WorklensClient {
    runtime: Arc<Runtime>,
}

impl std::fmt::Debug for WorklensClient {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WorklensClient")
            .finish_non_exhaustive()
    }
}

static SHARED_RUNTIME: OnceLock<Arc<Runtime>> = OnceLock::new();

impl WorklensClient {
    /// Creates or attaches to the shared multi-threaded runtime used by UI hosts.
    pub fn new() -> Result<Self> {
        if let Some(existing) = SHARED_RUNTIME.get() {
            return Ok(Self {
                runtime: Arc::clone(existing),
            });
        }
        let runtime = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .worker_threads(2)
                .thread_name("worklens-sdk")
                .build()
                .map_err(|error| ClientError::RuntimeInit(error.to_string()))?,
        );
        let shared = SHARED_RUNTIME.get_or_init(|| Arc::clone(&runtime));
        Ok(Self {
            runtime: Arc::clone(shared),
        })
    }

    /// Returns a handle to the underlying Tokio runtime for background task spawning.
    #[must_use]
    pub fn handle(&self) -> tokio::runtime::Handle {
        self.runtime.handle().clone()
    }

    /// Ensures the shared `worklens-runtime` background service is listening.
    pub fn ensure_service(&self) -> Result<()> {
        let executable = std::env::current_exe()?;
        self.runtime
            .block_on(worklens_runtime::transport::ensure(&executable))?;
        Ok(())
    }

    /// Builds a protocol [`Request`] from typed components.
    #[must_use]
    pub fn build_request(operation: Operation, repository: Option<&str>, params: Value) -> Request {
        Request {
            version: PROTOCOL_VERSION,
            operation,
            repository: repository.map(ToOwned::to_owned),
            params,
        }
    }

    /// Executes an asynchronous IPC query against the local service.
    pub async fn request(
        &self,
        operation: Operation,
        repository: Option<&str>,
        params: Value,
    ) -> Result<Value> {
        let req = Self::build_request(operation, repository, params);
        let response = worklens_runtime::transport::send(&req).await?;
        unwrap_response(response)
    }

    /// Executes an asynchronous IPC query and deserializes its `data` payload.
    pub async fn request_typed<T: DeserializeOwned>(
        &self,
        operation: Operation,
        repository: Option<&str>,
        params: Value,
    ) -> Result<T> {
        let value = self.request(operation, repository, params).await?;
        Ok(serde_json::from_value(value)?)
    }

    /// Executes a blocking IPC query on the shared Tokio runtime.
    pub fn request_blocking(
        &self,
        operation: Operation,
        repository: Option<&str>,
        params: Value,
    ) -> Result<Value> {
        self.runtime
            .block_on(self.request(operation, repository, params))
    }

    /// Spawns a non-blocking async task on the shared Tokio runtime.
    pub fn spawn<F>(&self, future: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: std::future::Future + Send + 'static,
        F::Output: Send + 'static,
    {
        self.runtime.spawn(future)
    }

    /// Executes CPU-intensive work on Tokio's blocking pool without blocking the UI thread.
    pub fn spawn_blocking<F, R>(&self, job: F) -> tokio::task::JoinHandle<R>
    where
        F: FnOnce() -> R + Send + 'static,
        R: Send + 'static,
    {
        self.runtime.spawn_blocking(job)
    }

    /// Starts watching `root` inside the SDK's Tokio runtime context.
    pub fn watch_repository<F>(&self, root: &Path, on_events: F) -> Result<FileWatcher>
    where
        F: Fn(Vec<FileChangeEvent>) + Send + Sync + 'static,
    {
        let _guard = self.runtime.enter();
        Ok(worklens_runtime::watcher::watch(root, on_events)?)
    }
}

/// Unwraps a [`Response`], turning `Response.error` into [`ClientError::Service`].
pub fn unwrap_response(response: Response) -> Result<Value> {
    if let Some(error) = response.error {
        return Err(ClientError::Service(error));
    }
    Ok(response.data)
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tempfile::tempdir;
    use worklens_core::{Operation, PROTOCOL_VERSION, Response};

    use super::{ClientError, WorklensClient, confine_source_path, unwrap_response};

    #[test]
    fn builds_protocol_requests_with_current_version() {
        let req = WorklensClient::build_request(
            Operation::Status,
            Some("/tmp/repo"),
            json!({ "refresh": true }),
        );
        assert_eq!(req.version, PROTOCOL_VERSION);
        assert!(matches!(req.operation, Operation::Status));
        assert_eq!(req.repository.as_deref(), Some("/tmp/repo"));
        assert_eq!(req.params["refresh"], json!(true));
    }

    #[test]
    fn unwraps_success_and_rejects_service_errors() {
        let ok = Response::success(json!({ "ready": true }));
        assert_eq!(unwrap_response(ok).expect("data")["ready"], json!(true));

        let err = Response::failure("repository untrusted");
        let parsed = unwrap_response(err).expect_err("service failure");
        assert!(matches!(parsed, ClientError::Service(msg) if msg == "repository untrusted"));
    }

    #[test]
    fn confines_relative_paths_and_blocks_escapes() {
        let dir = tempdir().expect("tempdir");
        std::fs::create_dir_all(dir.path().join("src")).expect("mkdir");
        std::fs::write(dir.path().join("src/lib.rs"), "pub fn ok() {}").expect("write");

        let safe = confine_source_path(dir.path(), "src/lib.rs").expect("confined");
        assert!(safe.ends_with("src/lib.rs"));

        assert!(confine_source_path(dir.path(), "../secret").is_err());
        assert!(confine_source_path(dir.path(), "/etc/passwd").is_err());
    }
}
