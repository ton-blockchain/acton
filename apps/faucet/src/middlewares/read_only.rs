use super::{AirdropClient, ClientContext};
use axum::{
    Extension, Json,
    extract::{Request, State},
    http::StatusCode,
    middleware::Next,
    response::{IntoResponse, Response},
};
use faucet_config::Config;
use serde::Serialize;
use std::sync::Arc;

#[derive(Serialize)]
struct ErrorResponse {
    error: &'static str,
}

pub async fn require_faucet_writable(
    State(config): State<Arc<Config>>,
    Extension(client): Extension<ClientContext>,
    request: Request,
    next: Next,
) -> Response {
    if config.faucet.read_only {
        return response_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Faucet is in read-only mode",
        )
        .into_response();
    }

    let enabled = match client.client_kind {
        AirdropClient::Actonscan => config.faucet.web_enabled,
        AirdropClient::Acton => config.faucet.cli_enabled,
    };
    if !enabled {
        return response_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Faucet is in read-only mode",
        )
        .into_response();
    }

    next.run(request).await
}

fn response_error(status: StatusCode, error: &'static str) -> (StatusCode, Json<ErrorResponse>) {
    (status, Json(ErrorResponse { error }))
}
