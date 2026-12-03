//! Access decisions for served upload URLs.

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse as _, Response};
use rusqlite::params;

use crate::server::{AppState, current};

/// Draft-only media URLs require their owner's session. Public deduplicated files retain public access.
pub(in crate::server) async fn private_media_guard(
    State(state): State<Arc<AppState>>,
    request: Request,
    next: Next,
) -> Response {
    if !request.uri().path().starts_with("/uploads/") {
        return next.run(request).await;
    }
    let Ok(path) = normalized_upload_path(request.uri().path()) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let access=state.pool.call(move |conn| {
        let public:bool=conn.query_row("SELECT EXISTS(SELECT 1 FROM media m WHERE ? IN (m.public_path,m.original_public_path,m.thumbnail_public_path) AND (EXISTS(SELECT 1 FROM post_media pm JOIN posts p ON p.id=pm.post_id WHERE pm.media_id=m.id AND p.is_deleted=0) OR EXISTS(SELECT 1 FROM users WHERE profile_picture_media_id=m.id OR banner_media_id=m.id)))",[&path],|r|r.get(0))?;
        if public{return Ok(None)}
        let mut statement=conn.prepare("SELECT DISTINCT d.user_id FROM drafts d JOIN draft_media dm ON dm.draft_id=d.id JOIN media m ON m.id=dm.media_id WHERE ? IN (m.public_path,m.original_public_path,m.thumbnail_public_path) UNION SELECT r.user_id FROM recoverable_deletions r JOIN post_media pm ON pm.post_id=r.post_id JOIN media m ON m.id=pm.media_id WHERE ? IN (m.public_path,m.original_public_path,m.thumbnail_public_path) AND r.expires_at>unixepoch() UNION SELECT -1 FROM post_media pm JOIN posts p ON p.id=pm.post_id JOIN media m ON m.id=pm.media_id WHERE p.is_deleted=1 AND ? IN (m.public_path,m.original_public_path,m.thumbnail_public_path) UNION SELECT m.owner_user_id FROM media m WHERE m.owner_user_id IS NOT NULL AND ? IN (m.public_path,m.original_public_path,m.thumbnail_public_path) AND NOT EXISTS(SELECT 1 FROM post_media pm JOIN posts p ON p.id=pm.post_id WHERE pm.media_id=m.id AND p.is_deleted=1)")?;
        Ok(Some(statement.query_map(params![path,path,path,path],|r|r.get::<_,i64>(0))?.collect::<Result<Vec<_>,_>>()?))
    }).await;
    match access {
        Ok(None) => next.run(request).await,
        Ok(Some(owners)) => match current(&state, request.headers()).await {
            Ok(Some(user)) if owners.contains(&user.id) => next.run(request).await,
            _ => StatusCode::NOT_FOUND.into_response(),
        },
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

fn normalized_upload_path(path: &str) -> Result<String, ()> {
    let mut decoded = Vec::new();
    let mut bytes = path.as_bytes().iter().copied();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let a = bytes
                .next()
                .and_then(|b| char::from(b).to_digit(16))
                .ok_or(())?;
            let b = bytes
                .next()
                .and_then(|b| char::from(b).to_digit(16))
                .ok_or(())?;
            decoded.push(u8::try_from(a * 16 + b).map_err(|_| ())?);
        } else {
            decoded.push(byte);
        }
    }
    let path = String::from_utf8(decoded).map_err(|_| ())?;
    if path.contains('\\')
        || path.contains('\0')
        || path.split('/').any(|s| matches!(s, "." | ".."))
    {
        return Err(());
    }
    Ok(format!(
        "/{}",
        path.split('/')
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("/")
    ))
}
