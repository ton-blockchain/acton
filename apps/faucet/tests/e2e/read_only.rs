use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
    middleware::{from_fn, from_fn_with_state},
    routing::post,
};
use faucet::middlewares::{
    AirdropClient, require_actonscan_origin, require_airdrop_headers, require_faucet_writable,
};
use faucet_config::Config;
use std::sync::Arc;
use tower::ServiceExt;

use super::pow::config;

#[tokio::test]
async fn web_and_cli_can_be_disabled_independently() {
    for (web, cli) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut config = config(true);
        config.faucet.web_enabled = web;
        config.faucet.cli_enabled = cli;
        let app = airdrop_app(config);
        for path in ["/challenge", "/claim"] {
            for (client, enabled) in [(AirdropClient::Actonscan, web), (AirdropClient::Acton, cli)]
            {
                let response = request(&app, path, client).await;
                if enabled {
                    assert_eq!(response.status(), StatusCode::OK);
                    assert_eq!(response_body(response).await, "ok");
                } else {
                    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
                    assert_eq!(
                        response_body(response).await,
                        r#"{"error":"Faucet is in read-only mode"}"#
                    );
                }
            }
        }
    }
}

#[tokio::test]
async fn read_only_overrides_both_channel_settings() {
    let mut config = config(true);
    config.faucet.read_only = true;
    config.faucet.web_enabled = false;
    let app = airdrop_app(config);
    for path in ["/challenge", "/claim"] {
        for client in [AirdropClient::Actonscan, AirdropClient::Acton] {
            let response = request(&app, path, client).await;

            assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
            assert_eq!(
                response_body(response).await,
                r#"{"error":"Faucet is in read-only mode"}"#
            );
        }
    }
}

fn airdrop_app(config: Config) -> Router {
    let handler = post(|| async { "ok" }).route_layer(from_fn(require_actonscan_origin));
    Router::new()
        .route("/challenge", handler.clone())
        .route("/claim", handler)
        .route_layer(from_fn_with_state(
            Arc::new(config),
            require_faucet_writable,
        ))
        .route_layer(from_fn(require_airdrop_headers))
}

async fn request(app: &Router, path: &str, client: AirdropClient) -> axum::response::Response {
    let request = Request::post(path).header("x-device-uid", "default");
    let request = match client {
        AirdropClient::Acton => request.header("user-agent", "acton/1.0.0"),
        AirdropClient::Actonscan => request
            .header("x-acton-client", "actonscan/1.0.0")
            .header("origin", "https://faucet.ton.org"),
    };
    app.clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap()
}

async fn response_body(response: axum::response::Response) -> String {
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    String::from_utf8(bytes.to_vec()).unwrap()
}
