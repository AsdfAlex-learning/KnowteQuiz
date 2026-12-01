//! Guards and CORS policy for the web-mode server.
//!
//! Loopback-only binding plus the `Host`/`Origin` checks stop DNS rebinding and
//! cross-site writes; the CSP is added here because Tauri's CSP only covers the
//! desktop webview.

use axum::http::{header, HeaderValue, Method};
use axum::response::{IntoResponse, Response};
use tower_http::cors::CorsLayer;

pub(super) fn listener_addr(port: u16) -> String {
    format!("127.0.0.1:{}", port)
}

/// Reject DNS-rebinding requests before they reach any API handler.
/// Browsers always send `Host`; a missing header is allowed for local CLI and
/// in-process tests. IPv6 hosts are expected in bracketed form.
pub(super) fn host_is_allowed(host: Option<&str>) -> bool {
    let Some(raw) = host else {
        return true;
    };
    if raw == "::1" {
        return true;
    }
    let hostname = if let Some(rest) = raw.strip_prefix('[') {
        rest.split_once(']').map(|(name, _)| name).unwrap_or(rest)
    } else {
        raw.rsplit_once(':').map(|(name, _)| name).unwrap_or(raw)
    };
    matches!(hostname, "127.0.0.1" | "localhost" | "::1")
}

pub(super) async fn host_guard(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|value| value.to_str().ok());
    if !host_is_allowed(host) {
        return (
            axum::http::StatusCode::FORBIDDEN,
            "Forbidden: unexpected Host header",
        )
            .into_response();
    }
    next.run(request).await
}

/// Only these methods can mutate data. GET/HEAD/OPTIONS are left alone so the
/// read-only APIs (and browser preflight) keep working.
fn is_state_changing(method: &Method) -> bool {
    method == Method::POST
        || method == Method::PUT
        || method == Method::PATCH
        || method == Method::DELETE
}

/// Extract the host component of an `Origin` header without pulling in a URL
/// parser. Handles `http://127.0.0.1:14200`, `https://localhost`, and
/// `http://[::1]:14200`.
fn origin_host(origin: &str) -> Option<&str> {
    let rest = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))?;
    let authority = rest.split('/').next()?;
    if let Some(rest) = authority.strip_prefix('[') {
        rest.split(']').next()
    } else {
        Some(authority.split(':').next().unwrap_or(authority))
    }
}

pub(super) fn origin_is_loopback(origin: &str) -> bool {
    matches!(origin_host(origin), Some("127.0.0.1" | "localhost" | "::1"))
}

/// Browser-origin guard for state-changing requests.
///
/// The Host guard stops DNS rebinding, but it cannot stop a page served from
/// another origin from sending a simple (no-preflight) POST to loopback. CORS
/// only controls whether the response is readable; it does not stop the write.
/// State-changing requests must therefore come from a loopback origin (the app
/// itself or the Vite dev server) or from a non-browser client that omits
/// `Origin` (curl, local CLI, tests). Configured external origins are read-only
/// by design and are rejected for mutations.
pub(super) async fn origin_guard(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    if is_state_changing(request.method()) {
        let cross_site = request
            .headers()
            .get("sec-fetch-site")
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.eq_ignore_ascii_case("cross-site"));
        if cross_site {
            return (
                axum::http::StatusCode::FORBIDDEN,
                "Forbidden: cross-site request",
            )
                .into_response();
        }

        if let Some(origin) = request
            .headers()
            .get(header::ORIGIN)
            .and_then(|value| value.to_str().ok())
        {
            if !origin_is_loopback(origin) {
                return (
                    axum::http::StatusCode::FORBIDDEN,
                    "Forbidden: unexpected Origin header",
                )
                    .into_response();
            }
        }
    }
    next.run(request).await
}

/// Security headers for the web-mode SPA and its API responses.
///
/// Tauri's CSP only applies to the desktop webview; the Axum server needs its
/// own headers. A route that already set a CSP (the sandboxed SVG asset route)
/// keeps its stricter value.
pub(super) async fn security_headers_guard(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();

    let x_frame_options = axum::http::HeaderName::from_static("x-frame-options");
    headers
        .entry(x_frame_options)
        .or_insert(HeaderValue::from_static("DENY"));

    let nosniff = axum::http::HeaderName::from_static("x-content-type-options");
    headers
        .entry(nosniff)
        .or_insert(HeaderValue::from_static("nosniff"));

    let referrer = axum::http::HeaderName::from_static("referrer-policy");
    headers
        .entry(referrer)
        .or_insert(HeaderValue::from_static("no-referrer"));

    let csp = axum::http::HeaderName::from_static("content-security-policy");
    if !headers.contains_key(&csp) {
        headers.insert(
            csp,
            HeaderValue::from_static(
                "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; \
                 img-src 'self' data: asset: http://asset.localhost; \
                 media-src 'self' data: asset: http://asset.localhost; \
                 font-src 'self' data:; connect-src 'self'; \
                 frame-ancestors 'none'; base-uri 'none'; object-src 'none'; \
                 form-action 'self'",
            ),
        );
    }

    response
}

pub(super) fn allowed_cors_origins() -> Vec<HeaderValue> {
    vec![
        HeaderValue::from_static("http://localhost:1420"),
        HeaderValue::from_static("http://127.0.0.1:1420"),
    ]
}

/// Combine the built-in dev origins with any user-configured extras.
/// Empty or malformed origin strings are ignored (they are user-entered).
pub(super) fn cors_origins(extra_origins: &[String]) -> Vec<HeaderValue> {
    let mut origins = allowed_cors_origins();
    for origin in extra_origins {
        let trimmed = origin.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(value) = HeaderValue::from_str(trimmed) {
            origins.push(value);
        }
    }
    origins
}

/// Build the CORS layer. Beyond the built-in dev origins, any origin listed in
/// `settings.cors.allow_origins` is permitted so external browser tools and
/// custom pages can consume the LLM-run API.
///
/// The layer is built once when the router is constructed, so changes to the
/// allow-list require a web-server restart.
pub(super) fn local_cors_layer(extra_origins: &[String]) -> CorsLayer {
    CorsLayer::new()
        .allow_origin(cors_origins(extra_origins))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::CONTENT_TYPE])
}
