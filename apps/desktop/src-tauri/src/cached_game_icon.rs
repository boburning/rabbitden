use super::AppState;
use rabbitden_core::{GameIconMode, LibraryLocation};
use tauri::{
    Manager, UriSchemeContext, UriSchemeResponder, Wry,
    http::{Method, Request, Response, StatusCode, header},
};

#[derive(Debug, PartialEq, Eq)]
struct ArtRequest {
    system_id: u32,
    game_id: u32,
    asset: String,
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
        let mut fields = uri.path().strip_prefix('/')?.split('-');
        let system_id = public_id(fields.next()?)?;
        let game_id = public_id(fields.next()?)?;
        let asset = fields.next()?;
        if fields.next().is_some()
            || !(1..=12).contains(&asset.len())
            || !asset.bytes().all(|byte| byte.is_ascii_digit())
        {
            return None;
        }
        Some(Self {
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
        responder.respond(image_response(None));
        return;
    };
    let app = context.app_handle().clone();
    tauri::async_runtime::spawn(async move {
        let image = match app.try_state::<AppState>() {
            Some(state) => cached_icon(&state, icon).await,
            None => None,
        };
        responder.respond(image_response(image));
    });
}

async fn cached_icon(state: &AppState, icon: ArtRequest) -> Option<Vec<u8>> {
    let _read = state.cached_icon_reads.acquire().await.ok()?;
    let channel = match &state.location {
        LibraryLocation::Channel(channel) => Some(*channel),
        LibraryLocation::Explicit(_) => None,
    };
    let result = state
        .library()
        .await
        .ok()?
        .ra_game_icon(
            channel,
            icon.system_id,
            icon.game_id,
            GameIconMode::CacheOnly,
        )
        .await
        .ok()?;
    let path = format!("/Images/{}.png", icon.asset);
    if result.source_path.as_deref() != Some(path.as_str()) {
        return None;
    }
    result.png
}

fn image_response(image: Option<Vec<u8>>) -> Response<Vec<u8>> {
    let (status, bytes) = image.map_or((StatusCode::NOT_FOUND, Vec::new()), |bytes| {
        (StatusCode::OK, bytes)
    });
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
            header::HeaderValue::from_static("image/png"),
        );
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_exact_game_and_asset_identifiers() {
        let valid = Request::get("raden-icon://localhost/4-9172-058804")
            .body(Vec::new())
            .unwrap();
        assert_eq!(
            ArtRequest::parse(&valid),
            Some(ArtRequest {
                system_id: 4,
                game_id: 9172,
                asset: "058804".into()
            })
        );
        for url in [
            "raden-icon://localhost/4-9172-058804?other=true",
            "raden-icon://other/4-9172-058804",
            "raden-icon://localhost/0-9172-058804",
            "raden-icon://localhost/4-9172-%2fetc",
            "raden-icon://localhost/4-9172-058804.png",
            "raden-icon://localhost/4-4294967296-058804",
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
