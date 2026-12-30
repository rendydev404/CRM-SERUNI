//! Tampilan React hasil `pnpm build` ikut di dalam binary.
use axum::{body::Body, http::{HeaderMap, StatusCode, Uri, header}, response::{IntoResponse, Response}};

#[derive(rust_embed::RustEmbed)]
#[folder = "web/dist"]
#[allow_missing = true]
struct Dist;

pub async fn serve(uri: Uri, headers: HeaderMap) -> Response {
    let path = uri.path().trim_start_matches('/');
    let path = if !path.is_empty() && Dist::get(path).is_some() {
        path
    } else if path.starts_with("assets/") || path.starts_with("api/") {
        return StatusCode::NOT_FOUND.into_response();
    } else {
        "index.html"
    };
    // Salinan .br / .gz dibuat saat build, jadi tidak ada kompresi ulang di tiap permintaan.
    let accept = headers.get(header::ACCEPT_ENCODING).and_then(|h| h.to_str().ok()).unwrap_or("");
    let packed = [("br", "br"), ("gzip", "gz")].into_iter().filter(|(e, _)| accept.contains(e)).find_map(|(e, x)| Dist::get(&format!("{path}.{x}")).map(|f| (f, e)));
    let (file, encoding) = match packed {
        Some((f, e)) => (f, Some(e)),
        None => match Dist::get(path) {
            Some(f) => (f, None),
            None => return (StatusCode::SERVICE_UNAVAILABLE, "Tampilan belum dibangun. Jalankan pnpm build di folder web.").into_response(),
        },
    };
    let mut res = Response::builder()
        .header(header::CONTENT_TYPE, mime_guess::from_path(path).first_or_octet_stream().as_ref())
        .header(header::VARY, "accept-encoding")
        .header(header::CACHE_CONTROL, if path.starts_with("assets/") { "public, max-age=31536000, immutable" } else { "no-cache" });
    if let Some(e) = encoding {
        res = res.header(header::CONTENT_ENCODING, e);
    }
    res.body(Body::from(file.data.into_owned())).expect("respons berkas")
}
