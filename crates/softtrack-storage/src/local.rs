use std::path::PathBuf;

use async_trait::async_trait;
use softtrack_core::storage::{BlobStorage, StorageError};
use tracing::instrument;

/// Local filesystem blob storage.
///
/// Files are stored at `{base_dir}/{key}` with content-type metadata in
/// a sidecar file at `{base_dir}/{key}.meta`.
pub struct LocalStorage {
    base_dir: PathBuf,
}

impl LocalStorage {
    pub fn new(base_dir: impl Into<PathBuf>) -> Self {
        Self {
            base_dir: base_dir.into(),
        }
    }

    /// Resolve the full path for a given key.
    fn data_path(&self, key: &str) -> PathBuf {
        self.base_dir.join(key)
    }

    /// Resolve the sidecar metadata path for a given key.
    fn meta_path(&self, key: &str) -> PathBuf {
        let mut path = self.base_dir.join(key);
        let mut name = path
            .file_name()
            .unwrap_or_default()
            .to_os_string();
        name.push(".meta");
        path.set_file_name(name);
        path
    }
}

#[async_trait]
impl BlobStorage for LocalStorage {
    #[instrument(skip(self, data), fields(key = %key, size = data.len()))]
    async fn put(&self, key: &str, data: &[u8], content_type: &str) -> Result<(), StorageError> {
        let data_path = self.data_path(key);
        let meta_path = self.meta_path(key);

        // Create intermediate directories if they don't exist.
        if let Some(parent) = data_path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| StorageError::Io(e.to_string()))?;
        }

        tokio::fs::write(&data_path, data)
            .await
            .map_err(|e| StorageError::Io(e.to_string()))?;

        tokio::fs::write(&meta_path, content_type.as_bytes())
            .await
            .map_err(|e| StorageError::Io(e.to_string()))?;

        Ok(())
    }

    #[instrument(skip(self), fields(key = %key))]
    async fn get(&self, key: &str) -> Result<Vec<u8>, StorageError> {
        let data_path = self.data_path(key);

        tokio::fs::read(&data_path).await.map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                StorageError::NotFound(key.to_string())
            } else {
                StorageError::Io(e.to_string())
            }
        })
    }

    #[instrument(skip(self), fields(key = %key))]
    async fn delete(&self, key: &str) -> Result<(), StorageError> {
        let data_path = self.data_path(key);
        let meta_path = self.meta_path(key);

        // Remove the data file.
        tokio::fs::remove_file(&data_path).await.map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                StorageError::NotFound(key.to_string())
            } else {
                StorageError::Io(e.to_string())
            }
        })?;

        // Remove the meta file (best-effort; it might not exist if put was partial).
        let _ = tokio::fs::remove_file(&meta_path).await;

        Ok(())
    }

    #[instrument(skip(self), fields(key = %key))]
    async fn exists(&self, key: &str) -> Result<bool, StorageError> {
        let data_path = self.data_path(key);

        match tokio::fs::metadata(&data_path).await {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(StorageError::Io(e.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn put_and_get() {
        let dir = tempfile::tempdir().unwrap();
        let storage = LocalStorage::new(dir.path());

        storage
            .put("test/blob.png", b"image-data", "image/png")
            .await
            .unwrap();

        let data = storage.get("test/blob.png").await.unwrap();
        assert_eq!(data, b"image-data");

        // Verify the meta sidecar was written.
        let meta = tokio::fs::read_to_string(dir.path().join("test/blob.png.meta"))
            .await
            .unwrap();
        assert_eq!(meta, "image/png");
    }

    #[tokio::test]
    async fn get_not_found() {
        let dir = tempfile::tempdir().unwrap();
        let storage = LocalStorage::new(dir.path());

        let err = storage.get("missing").await.unwrap_err();
        assert!(matches!(err, StorageError::NotFound(_)));
    }

    #[tokio::test]
    async fn exists_returns_false_for_missing() {
        let dir = tempfile::tempdir().unwrap();
        let storage = LocalStorage::new(dir.path());

        assert!(!storage.exists("nope").await.unwrap());
    }

    #[tokio::test]
    async fn exists_returns_true_after_put() {
        let dir = tempfile::tempdir().unwrap();
        let storage = LocalStorage::new(dir.path());

        storage.put("a", b"data", "text/plain").await.unwrap();
        assert!(storage.exists("a").await.unwrap());
    }

    #[tokio::test]
    async fn delete_removes_data_and_meta() {
        let dir = tempfile::tempdir().unwrap();
        let storage = LocalStorage::new(dir.path());

        storage.put("x", b"data", "text/plain").await.unwrap();
        assert!(storage.exists("x").await.unwrap());

        storage.delete("x").await.unwrap();
        assert!(!storage.exists("x").await.unwrap());

        // Meta file should also be gone.
        assert!(!dir.path().join("x.meta").exists());
    }

    #[tokio::test]
    async fn delete_not_found() {
        let dir = tempfile::tempdir().unwrap();
        let storage = LocalStorage::new(dir.path());

        let err = storage.delete("missing").await.unwrap_err();
        assert!(matches!(err, StorageError::NotFound(_)));
    }
}
