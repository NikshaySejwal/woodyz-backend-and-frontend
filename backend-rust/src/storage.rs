use std::io::Cursor;
use std::sync::Arc;
use std::time::Duration;

use aws_sdk_s3::{presigning::PresigningConfig, primitives::ByteStream, Client};
use image::{ImageFormat, ImageReader, Limits};
use tokio::sync::OnceCell;
use uuid::Uuid;

use crate::error::ApiError;

pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;
const MAX_IMAGE_DIMENSION: u32 = 4096;

#[derive(Clone)]
pub struct StorageClient {
    inner: Option<Arc<S3Storage>>,
}

struct S3Storage {
    bucket: String,
    key_prefix: String,
    client: OnceCell<Client>,
}

impl StorageClient {
    pub fn new(bucket: Option<String>, key_prefix: String) -> Self {
        let trimmed_prefix = key_prefix.trim_matches('/').to_string();
        let inner = bucket.and_then(|b| {
            let trimmed = b.trim().to_string();
            if trimmed.is_empty() {
                None
            } else {
                Some(Arc::new(S3Storage {
                    bucket: trimmed,
                    key_prefix: if trimmed_prefix.is_empty() {
                        "uploads".to_string()
                    } else {
                        trimmed_prefix
                    },
                    client: OnceCell::new(),
                }))
            }
        });
        Self { inner }
    }

    async fn s3(&self) -> Result<(&S3Storage, &Client), ApiError> {
        let cfg = self.inner.as_ref().ok_or(ApiError::ServiceUnavailable)?;
        let client = cfg
            .client
            .get_or_init(|| async {
                let aws_cfg = aws_config::load_from_env().await;
                Client::new(&aws_cfg)
            })
            .await;
        Ok((cfg.as_ref(), client))
    }

    /// Validates, decodes, re-encodes pixels (stripping metadata/trailing payloads),
    /// and uploads `<uuid>.<ext>` to S3, returning `"/uploads/<uuid>.<ext>"`.
    pub async fn put_image(&self, bytes: &[u8]) -> Result<String, ApiError> {
        let (encoded, ext, content_type) = sanitize_and_reencode_image(bytes)?;
        let (cfg, client) = self.s3().await?;
        let filename = format!("{}.{ext}", Uuid::new_v4());
        let key = format!("{}/{filename}", cfg.key_prefix);

        client
            .put_object()
            .bucket(&cfg.bucket)
            .key(&key)
            .content_type(content_type)
            .body(ByteStream::from(encoded))
            .send()
            .await
            .map_err(|e| {
                tracing::error!(error = %e, key = %key, "S3 image upload failed");
                ApiError::Internal
            })?;

        Ok(format!("/uploads/{filename}"))
    }

    /// Generates a short-lived presigned S3 GET URL for a validated image filename.
    pub async fn presign_get_url(&self, filename: &str, ttl_secs: u64) -> Result<String, ApiError> {
        let _ = is_valid_image_filename(filename)
            .ok_or_else(|| ApiError::NotFound("Image not found".to_string()))?;
        let (cfg, client) = self.s3().await?;
        let key = format!("{}/{filename}", cfg.key_prefix);
        let presign_cfg =
            PresigningConfig::expires_in(Duration::from_secs(ttl_secs)).map_err(|e| {
                tracing::error!(error = %e, "invalid S3 presign duration");
                ApiError::Internal
            })?;

        let presigned = client
            .get_object()
            .bucket(&cfg.bucket)
            .key(&key)
            .presigned(presign_cfg)
            .await
            .map_err(|e| {
                tracing::error!(error = %e, key = %key, "S3 presign failed");
                ApiError::Internal
            })?;

        Ok(presigned.uri().to_string())
    }
}

/// Decodes and re-encodes JPEG, PNG, or GIF images (<= 5 MB, <= 4096x4096) to strip
/// embedded payloads, metadata, and trailing bytes.
pub fn sanitize_and_reencode_image(
    bytes: &[u8],
) -> Result<(Vec<u8>, &'static str, &'static str), ApiError> {
    if bytes.is_empty() {
        return Err(ApiError::BadRequest("Image file is required".to_string()));
    }
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(ApiError::BadRequest(
            "Image file exceeds the 5MB limit".to_string(),
        ));
    }

    let format = image::guess_format(bytes).map_err(|_| {
        ApiError::BadRequest("Only JPEG, PNG, and GIF images are supported".to_string())
    })?;
    let (ext, content_type) = match format {
        ImageFormat::Jpeg => ("jpg", "image/jpeg"),
        ImageFormat::Png => ("png", "image/png"),
        ImageFormat::Gif => ("gif", "image/gif"),
        _ => {
            return Err(ApiError::BadRequest(
                "Only JPEG, PNG, and GIF images are supported".to_string(),
            ));
        }
    };

    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_DIMENSION);
    limits.max_image_height = Some(MAX_IMAGE_DIMENSION);
    reader.limits(limits);

    let decoded = reader
        .decode()
        .map_err(|_| ApiError::BadRequest("Uploaded file is not a valid image".to_string()))?;

    let mut out = Cursor::new(Vec::new());
    decoded
        .write_to(&mut out, format)
        .map_err(|_| ApiError::Internal)?;

    Ok((out.into_inner(), ext, content_type))
}

/// Enforces strict canonical lowercase `<uuid>.(jpg|png|gif)` matching Java's
/// `ProductImageStorageService.findStoredImage`, returning the MIME type.
pub fn is_valid_image_filename(filename: &str) -> Option<&'static str> {
    let (id, ext) = filename.rsplit_once('.')?;
    let content_type = match ext {
        "jpg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        _ => return None,
    };
    let parsed = Uuid::parse_str(id).ok()?;
    if parsed.hyphenated().to_string() != id {
        return None;
    }
    Some(content_type)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgba};

    #[test]
    fn validates_strict_uuid_image_filenames() {
        let id = Uuid::new_v4().to_string();
        assert_eq!(
            is_valid_image_filename(&format!("{id}.png")),
            Some("image/png")
        );
        assert_eq!(
            is_valid_image_filename(&format!("{id}.jpg")),
            Some("image/jpeg")
        );
        assert_eq!(
            is_valid_image_filename(&format!("{id}.gif")),
            Some("image/gif")
        );
        assert_eq!(is_valid_image_filename(&format!("{id}.svg")), None);
        assert_eq!(is_valid_image_filename("../secret.png"), None);
        assert_eq!(is_valid_image_filename("not-a-uuid.png"), None);
        assert_eq!(
            is_valid_image_filename(&format!("{}.png", id.to_ascii_uppercase())),
            None
        );
    }

    #[test]
    fn reencodes_png_and_strips_trailing_payload() {
        let img = ImageBuffer::from_pixel(2, 2, Rgba([10u8, 20, 30, 255]));
        let mut raw = Cursor::new(Vec::new());
        img.write_to(&mut raw, ImageFormat::Png).unwrap();
        let mut tainted = raw.into_inner();
        tainted.extend_from_slice(b"TRAILING_EVIL_PAYLOAD");

        let (cleaned, ext, content_type) = sanitize_and_reencode_image(&tainted).unwrap();
        assert_eq!(ext, "png");
        assert_eq!(content_type, "image/png");
        assert!(!cleaned.windows(8).any(|w| w == b"TRAILING"));
    }

    #[test]
    fn rejects_empty_oversized_and_non_image_bytes() {
        assert!(sanitize_and_reencode_image(&[]).is_err());
        assert!(sanitize_and_reencode_image(b"<svg></svg>").is_err());
        let big = vec![0u8; MAX_IMAGE_BYTES + 1];
        assert!(sanitize_and_reencode_image(&big).is_err());
    }
}
