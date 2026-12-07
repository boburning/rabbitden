use super::AppState;
use rabbitden_core::{GameIconMode, LibraryLocation};
use std::sync::Arc;
use tauri::{
    Manager, UriSchemeContext, UriSchemeResponder, Wry,
    http::{Method, Request, Response, StatusCode, header},
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

const MAX_ACTIVE_READS: usize = 4;
// Discover pages contain 30 rows. Allow the current and a recently replaced
// page to request icons without letting the WebView grow the queue indefinitely.
const MAX_PENDING_REQUESTS: usize = 60;

pub(super) struct RequestBudget {
    pending: Arc<Semaphore>,
    active: Semaphore,
}

impl RequestBudget {
    pub(super) fn new() -> Self {
        Self::with_limits(MAX_PENDING_REQUESTS, MAX_ACTIVE_READS)
    }

    /// Bound queued and concurrent reads for another custom image scheme.
    pub(super) fn with_limits(pending: usize, active: usize) -> Self {
        Self {
            pending: Arc::new(Semaphore::new(pending)),
            active: Semaphore::new(active),
        }
    }

    /// Admit a request before spawning work for it, or refuse it when the queue is full.
    pub(super) fn admit(&self) -> Option<OwnedSemaphorePermit> {
        Arc::clone(&self.pending).try_acquire_owned().ok()
    }

    /// Wait for one of the concurrent read slots.
    pub(super) async fn read(&self) -> Option<tokio::sync::SemaphorePermit<'_>> {
        self.active.acquire().await.ok()
    }
}

#[derive(Debug, PartialEq, Eq)]
enum ArtRequest {
    Catalog {
        system_id: u32,
        game_id: u32,
        asset: String,
    },
    Game(u32),
}

impl ArtRequest {
    fn parse(request: &Request<Vec<u8>>) -> Option<Self> {
        let uri = request.uri();
        if request.method() != Method::GET
            || !request.body().is_empty()
            || uri.query().is_some()
            || !matches!(uri.host(), Some("localhost" | "raden-icon.localhost"))
        {
            return None;
        }
        let path = uri.path().strip_prefix('/')?;
        if let Some(game) = path.strip_prefix("game-") {
            return public_id(game).map(Self::Game);
        }
        let mut fields = path.split('-');
        let system_id = public_id(fields.next()?)?;
        let game_id = public_id(fields.next()?)?;
        let asset = fields.next()?;
        if fields.next().is_some()
            || !(1..=12).contains(&asset.len())
            || !asset.bytes().all(|byte| byte.is_ascii_digit())
        {
            return None;
        }
        Some(Self::Catalog {
            system_id,
            game_id,
            asset: asset.to_owned(),
        })
    }
}

fn public_id(value: &str) -> Option<u32> {
    if value.is_empty()
        || value.starts_with('0')
        || !value.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    value.parse().ok()
}

pub(crate) fn respond(
    context: UriSchemeContext<'_, Wry>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let Some(icon) = ArtRequest::parse(&request).filter(|_| context.webview_label() == "main")
    else {
        responder.respond(image_response(StatusCode::NOT_FOUND, Vec::new(), PNG));
        return;
    };
    let app = context.app_handle().clone();
    let Some(state) = app.try_state::<AppState>() else {
        responder.respond(image_response(StatusCode::NOT_FOUND, Vec::new(), PNG));
        return;
    };
    let Some(admission) = state.cached_icon_budget.admit() else {
        responder.respond(image_response(
            StatusCode::SERVICE_UNAVAILABLE,
            Vec::new(),
            PNG,
        ));
        return;
    };
    tauri::async_runtime::spawn(async move {
        let _admission = admission;
        let image = match app.try_state::<AppState>() {
            Some(state) => cached_icon(&state, icon).await,
            None => None,
        };
        let response = image.map_or_else(
            || image_response(StatusCode::NOT_FOUND, Vec::new(), PNG),
            |bytes| image_response(StatusCode::OK, bytes, PNG),
        );
        responder.respond(response);
    });
}

async fn cached_icon(state: &AppState, icon: ArtRequest) -> Option<Vec<u8>> {
    let _read = state.cached_icon_budget.read().await?;
    let channel = match &state.location {
        LibraryLocation::Channel(channel) => Some(*channel),
        LibraryLocation::Explicit(_) => None,
    };
    let library = state.library().await.ok()?;
    match icon {
        ArtRequest::Game(game_id) => library.cached_game_page_icon(channel, game_id).await.ok()?,
        ArtRequest::Catalog {
            system_id,
            game_id,
            asset,
        } => {
            let result = library
                .ra_game_icon(channel, system_id, game_id, GameIconMode::CacheOnly)
                .await
                .ok()?;
            let path = format!("/Images/{asset}.png");
            if result.source_path.as_deref() != Some(path.as_str()) {
                return None;
            }
            result.png
        }
    }
}

const PNG: &str = "image/png";

/// An uncached, non-sniffed image response. `content_type` applies only to a successful one.
pub(super) fn image_response(
    status: StatusCode,
    bytes: Vec<u8>,
    content_type: &'static str,
) -> Response<Vec<u8>> {
    let mut response = Response::new(bytes);
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        header::HeaderValue::from_static("nosniff"),
    );
    if status == StatusCode::OK {
        headers.insert(
            header::CONTENT_TYPE,
            header::HeaderValue::from_static(content_type),
        );
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_pending_requests_before_spawning_and_recovers_after_release() {
        let budget = RequestBudget::new();
        let mut admitted: Vec<_> = (0..MAX_PENDING_REQUESTS)
            .map(|_| budget.admit().unwrap())
            .collect();
        assert_eq!(budget.active.available_permits(), MAX_ACTIVE_READS);
        assert!(budget.admit().is_none());
        drop(admitted.pop());
        assert!(budget.admit().is_some());
    }

    #[test]
    fn accepts_only_exact_game_and_asset_identifiers() {
        let valid = Request::get("raden-icon://localhost/4-9172-058804")
            .body(Vec::new())
            .unwrap();
        assert_eq!(
            ArtRequest::parse(&valid),
            Some(ArtRequest::Catalog {
                system_id: 4,
                game_id: 9172,
                asset: "058804".into()
            })
        );
        let game = Request::get("raden-icon://localhost/game-9172")
            .body(Vec::new())
            .unwrap();
        assert_eq!(ArtRequest::parse(&game), Some(ArtRequest::Game(9172)));
        for url in [
            "raden-icon://localhost/4-9172-058804?other=true",
            "raden-icon://other/4-9172-058804",
            "raden-icon://localhost/0-9172-058804",
            "raden-icon://localhost/4-9172-%2fetc",
            "raden-icon://localhost/4-9172-058804.png",
            "raden-icon://localhost/4-4294967296-058804",
            "raden-icon://localhost/game-0",
            "raden-icon://localhost/game-9172-058804",
            "raden-icon://localhost/game-9172?system=4",
        ] {
            let request = Request::get(url).body(Vec::new()).unwrap();
            assert!(ArtRequest::parse(&request).is_none(), "{url}");
        }
        let post = Request::post("raden-icon://localhost/4-9172-058804")
            .body(Vec::new())
            .unwrap();
        assert!(ArtRequest::parse(&post).is_none());
    }
}
