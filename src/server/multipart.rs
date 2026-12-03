//! Shared bounded text reads for multipart forms.

use axum::extract::multipart::Field;

use crate::errors::{AppError, AppResult};

/// Bound multipart metadata independently from the much larger file-body cap.
pub(super) async fn read_form_text(mut field: Field<'_>) -> AppResult<String> {
    read_limited_text_field(&mut field, 64 * 1024).await
}

/// Reads a text multipart field with a byte cap so an oversized field cannot
/// force unbounded buffering.
pub(super) async fn read_limited_text_field(
    field: &mut Field<'_>,
    max_bytes: u64,
) -> AppResult<String> {
    let mut bytes = Vec::new();
    while let Some(chunk) = field
        .chunk()
        .await
        .map_err(|err| AppError::BadRequest(err.to_string()))?
    {
        if u64::try_from(bytes.len() + chunk.len()).unwrap_or(u64::MAX) > max_bytes {
            return Err(AppError::BadRequest(
                "a multipart form field is too large".to_owned(),
            ));
        }
        bytes.extend_from_slice(&chunk);
    }
    String::from_utf8(bytes).map_err(|_utf8| AppError::BadRequest("invalid form value".to_owned()))
}
