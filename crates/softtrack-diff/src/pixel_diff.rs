use std::io::Cursor;
use std::sync::Arc;

use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder};
use softtrack_core::models::Screenshot;
use softtrack_core::storage::{BlobStorage, StorageError};

/// Threshold for per-channel absolute difference. If any of R, G, or B
/// differs by more than this value the pixel is considered changed.
const CHANNEL_THRESHOLD: u8 = 10;

/// RGBA color for unchanged pixels in the diff overlay (semi-transparent gray).
const UNCHANGED_COLOR: [u8; 4] = [128, 128, 128, 77];

/// RGBA color for changed pixels in the diff overlay (bright magenta).
const CHANGED_COLOR: [u8; 4] = [255, 0, 255, 255];

/// Axis-aligned bounding rectangle.
#[derive(Debug, Clone)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Result of comparing two screenshots pixel-by-pixel.
#[derive(Debug)]
pub struct DiffResult {
    /// Number of pixels that exceed the change threshold.
    pub changed_pixels: u64,
    /// Total number of pixels in the image.
    pub total_pixels: u64,
    /// Percentage of pixels that changed (0.0 .. 100.0).
    pub change_percentage: f64,
    /// PNG-encoded diff overlay image.
    pub diff_image: Vec<u8>,
    /// Bounding box of the changed region, or `None` if no pixels changed.
    pub bounding_box: Option<Rect>,
}

#[derive(Debug, thiserror::Error)]
pub enum DiffError {
    #[error("storage error: {0}")]
    Storage(#[from] StorageError),
    #[error("image decode error: {0}")]
    ImageDecode(String),
    #[error("dimension mismatch: {0}x{1} vs {2}x{3}")]
    DimensionMismatch(u32, u32, u32, u32),
}

/// Service for computing pixel-level diffs between two screenshots stored in
/// blob storage.
pub struct DiffService {
    storage: Arc<dyn BlobStorage>,
}

impl DiffService {
    pub fn new(storage: Arc<dyn BlobStorage>) -> Self {
        Self { storage }
    }

    /// Compare two screenshots and produce a pixel-level diff.
    ///
    /// Both screenshots must have the same dimensions; otherwise a
    /// [`DiffError::DimensionMismatch`] is returned.
    pub async fn compare(
        &self,
        screenshot_a: &Screenshot,
        screenshot_b: &Screenshot,
    ) -> Result<DiffResult, DiffError> {
        // 1. Fetch both images from blob storage concurrently.
        let (bytes_a, bytes_b) = tokio::try_join!(
            self.fetch_blob(&screenshot_a.storage_key),
            self.fetch_blob(&screenshot_b.storage_key),
        )?;

        // 2. Decode both images.
        let img_a = image::load_from_memory(&bytes_a)
            .map_err(|e| DiffError::ImageDecode(e.to_string()))?
            .into_rgba8();
        let img_b = image::load_from_memory(&bytes_b)
            .map_err(|e| DiffError::ImageDecode(e.to_string()))?
            .into_rgba8();

        // 3. Verify dimensions match.
        let (w_a, h_a) = img_a.dimensions();
        let (w_b, h_b) = img_b.dimensions();
        if w_a != w_b || h_a != h_b {
            return Err(DiffError::DimensionMismatch(w_a, h_a, w_b, h_b));
        }

        let width = w_a;
        let height = h_a;
        let total_pixels = u64::from(width) * u64::from(height);

        // 4. Pixel-by-pixel comparison.
        let mut changed_pixels: u64 = 0;
        let mut diff_buf: Vec<u8> = Vec::with_capacity((width * height * 4) as usize);

        // Bounding-box accumulators.
        let mut min_x: u32 = width;
        let mut min_y: u32 = height;
        let mut max_x: u32 = 0;
        let mut max_y: u32 = 0;

        for y in 0..height {
            for x in 0..width {
                let px_a = img_a.get_pixel(x, y).0;
                let px_b = img_b.get_pixel(x, y).0;

                let changed = is_changed(px_a, px_b);

                if changed {
                    changed_pixels += 1;
                    diff_buf.extend_from_slice(&CHANGED_COLOR);

                    // Update bounding box.
                    if x < min_x {
                        min_x = x;
                    }
                    if x > max_x {
                        max_x = x;
                    }
                    if y < min_y {
                        min_y = y;
                    }
                    if y > max_y {
                        max_y = y;
                    }
                } else {
                    diff_buf.extend_from_slice(&UNCHANGED_COLOR);
                }
            }
        }

        // 5. Compute change percentage.
        let change_percentage = if total_pixels > 0 {
            (changed_pixels as f64 / total_pixels as f64) * 100.0
        } else {
            0.0
        };

        // 6. Encode diff overlay as PNG.
        let diff_image = encode_png(&diff_buf, width, height)?;

        // 7. Build bounding box (only if there were changed pixels).
        let bounding_box = if changed_pixels > 0 {
            Some(Rect {
                x: min_x,
                y: min_y,
                width: max_x - min_x + 1,
                height: max_y - min_y + 1,
            })
        } else {
            None
        };

        Ok(DiffResult {
            changed_pixels,
            total_pixels,
            change_percentage,
            diff_image,
            bounding_box,
        })
    }

    /// Helper to fetch a blob from storage, mapping the error into [`DiffError`].
    async fn fetch_blob(&self, key: &str) -> Result<Vec<u8>, DiffError> {
        self.storage.get(key).await.map_err(DiffError::Storage)
    }
}

/// Returns `true` if the absolute difference in any of the R, G, or B channels
/// exceeds [`CHANNEL_THRESHOLD`].
#[inline]
fn is_changed(a: [u8; 4], b: [u8; 4]) -> bool {
    let dr = (a[0] as i16 - b[0] as i16).unsigned_abs() as u8;
    let dg = (a[1] as i16 - b[1] as i16).unsigned_abs() as u8;
    let db = (a[2] as i16 - b[2] as i16).unsigned_abs() as u8;
    dr > CHANNEL_THRESHOLD || dg > CHANNEL_THRESHOLD || db > CHANNEL_THRESHOLD
}

/// Encode raw RGBA8 pixel data as a PNG byte vector.
fn encode_png(rgba_data: &[u8], width: u32, height: u32) -> Result<Vec<u8>, DiffError> {
    let mut buf: Vec<u8> = Vec::new();
    let cursor = Cursor::new(&mut buf);
    let encoder = PngEncoder::new(cursor);
    encoder
        .write_image(rgba_data, width, height, ExtendedColorType::Rgba8)
        .map_err(|e| DiffError::ImageDecode(format!("PNG encode error: {e}")))?;
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    use async_trait::async_trait;
    use image::{ImageBuffer, Rgba, RgbaImage};
    use std::collections::HashMap;
    use std::sync::Mutex;

    use chrono::Utc;
    use softtrack_core::models::{ImageFormat, RunId, ScreenshotId};

    /// A trivial in-memory blob store for tests.
    struct MemoryStorage {
        blobs: Mutex<HashMap<String, Vec<u8>>>,
    }

    impl MemoryStorage {
        fn new() -> Self {
            Self {
                blobs: Mutex::new(HashMap::new()),
            }
        }

        fn insert(&self, key: &str, data: Vec<u8>) {
            self.blobs.lock().unwrap().insert(key.to_string(), data);
        }
    }

    #[async_trait]
    impl BlobStorage for MemoryStorage {
        async fn put(&self, key: &str, data: &[u8], _ct: &str) -> Result<(), StorageError> {
            self.blobs
                .lock()
                .unwrap()
                .insert(key.to_string(), data.to_vec());
            Ok(())
        }

        async fn get(&self, key: &str) -> Result<Vec<u8>, StorageError> {
            self.blobs
                .lock()
                .unwrap()
                .get(key)
                .cloned()
                .ok_or_else(|| StorageError::NotFound(key.to_string()))
        }

        async fn delete(&self, key: &str) -> Result<(), StorageError> {
            self.blobs.lock().unwrap().remove(key);
            Ok(())
        }

        async fn exists(&self, key: &str) -> Result<bool, StorageError> {
            Ok(self.blobs.lock().unwrap().contains_key(key))
        }
    }

    fn make_screenshot(key: &str, w: u32, h: u32) -> Screenshot {
        Screenshot {
            id: ScreenshotId::new(),
            run_id: RunId::new(),
            name: "test".to_string(),
            workflow: None,
            storage_key: key.to_string(),
            content_hash: "abc".to_string(),
            width: w,
            height: h,
            format: ImageFormat::Png,
            file_size: 0,
            captured_at: Utc::now(),
        }
    }

    fn encode_rgba_image(img: &RgbaImage) -> Vec<u8> {
        let mut buf = Vec::new();
        let cursor = Cursor::new(&mut buf);
        let enc = PngEncoder::new(cursor);
        enc.write_image(
            img.as_raw(),
            img.width(),
            img.height(),
            ExtendedColorType::Rgba8,
        )
        .unwrap();
        buf
    }

    #[tokio::test]
    async fn identical_images_produce_zero_diff() {
        let storage = Arc::new(MemoryStorage::new());
        let img: RgbaImage = ImageBuffer::from_pixel(4, 4, Rgba([100, 150, 200, 255]));
        let png = encode_rgba_image(&img);
        storage.insert("a.png", png.clone());
        storage.insert("b.png", png);

        let svc = DiffService::new(storage);
        let sa = make_screenshot("a.png", 4, 4);
        let sb = make_screenshot("b.png", 4, 4);
        let result = svc.compare(&sa, &sb).await.unwrap();

        assert_eq!(result.changed_pixels, 0);
        assert_eq!(result.total_pixels, 16);
        assert!((result.change_percentage - 0.0).abs() < f64::EPSILON);
        assert!(result.bounding_box.is_none());
    }

    #[tokio::test]
    async fn completely_different_images() {
        let storage = Arc::new(MemoryStorage::new());
        let img_a: RgbaImage = ImageBuffer::from_pixel(2, 2, Rgba([0, 0, 0, 255]));
        let img_b: RgbaImage = ImageBuffer::from_pixel(2, 2, Rgba([255, 255, 255, 255]));
        storage.insert("a.png", encode_rgba_image(&img_a));
        storage.insert("b.png", encode_rgba_image(&img_b));

        let svc = DiffService::new(storage);
        let sa = make_screenshot("a.png", 2, 2);
        let sb = make_screenshot("b.png", 2, 2);
        let result = svc.compare(&sa, &sb).await.unwrap();

        assert_eq!(result.changed_pixels, 4);
        assert_eq!(result.total_pixels, 4);
        assert!((result.change_percentage - 100.0).abs() < f64::EPSILON);
        let bb = result.bounding_box.unwrap();
        assert_eq!((bb.x, bb.y, bb.width, bb.height), (0, 0, 2, 2));
    }

    #[tokio::test]
    async fn dimension_mismatch_returns_error() {
        let storage = Arc::new(MemoryStorage::new());
        let img_a: RgbaImage = ImageBuffer::from_pixel(4, 4, Rgba([0, 0, 0, 255]));
        let img_b: RgbaImage = ImageBuffer::from_pixel(8, 4, Rgba([0, 0, 0, 255]));
        storage.insert("a.png", encode_rgba_image(&img_a));
        storage.insert("b.png", encode_rgba_image(&img_b));

        let svc = DiffService::new(storage);
        let sa = make_screenshot("a.png", 4, 4);
        let sb = make_screenshot("b.png", 8, 4);
        let result = svc.compare(&sa, &sb).await;

        assert!(matches!(result, Err(DiffError::DimensionMismatch(4, 4, 8, 4))));
    }

    #[tokio::test]
    async fn single_changed_pixel_bounding_box() {
        let storage = Arc::new(MemoryStorage::new());
        let mut img_a: RgbaImage = ImageBuffer::from_pixel(10, 10, Rgba([100, 100, 100, 255]));
        let img_b = img_a.clone();
        // Change pixel at (5, 7) by more than the threshold.
        img_a.put_pixel(5, 7, Rgba([200, 100, 100, 255]));
        storage.insert("a.png", encode_rgba_image(&img_a));
        storage.insert("b.png", encode_rgba_image(&img_b));

        let svc = DiffService::new(storage);
        let sa = make_screenshot("a.png", 10, 10);
        let sb = make_screenshot("b.png", 10, 10);
        let result = svc.compare(&sa, &sb).await.unwrap();

        assert_eq!(result.changed_pixels, 1);
        let bb = result.bounding_box.unwrap();
        assert_eq!((bb.x, bb.y, bb.width, bb.height), (5, 7, 1, 1));
    }

    #[test]
    fn is_changed_within_threshold() {
        // Difference of exactly CHANNEL_THRESHOLD should NOT be considered changed.
        let a = [100, 100, 100, 255];
        let b = [110, 100, 100, 255]; // diff = 10 = threshold
        assert!(!is_changed(a, b));
    }

    #[test]
    fn is_changed_exceeds_threshold() {
        let a = [100, 100, 100, 255];
        let b = [111, 100, 100, 255]; // diff = 11 > threshold
        assert!(is_changed(a, b));
    }
}
