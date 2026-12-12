//! Attached networks use their existing RPC and cannot be stopped by Studio.

use acton_studio::{
    EnvironmentConfig, EnvironmentEndpoints, EnvironmentStatus, StudioEnvironment, StudioServer,
    StudioServerConfig,
};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::Request,
    routing::get,
};
use expect_test::expect;
use std::fmt::Write;
use tower::ServiceExt;

#[tokio::test]
async fn attached_network_routes_rpc_and_rejects_lifecycle_operations() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let upstream = tokio::spawn(async move {
        axum::serve(
            listener,
            Router::new().route(
                "/api/v2/getMasterchainInfo",
                get(|| async { "existing genesis" }),
            ),
        )
        .await
        .unwrap();
    });
    let environment = StudioEnvironment::new_external(
        "attached-market",
        "Existing market",
        EnvironmentStatus::Running,
        EnvironmentConfig::AttachedTonNetwork { global_id: -3 },
        EnvironmentEndpoints {
            api_v2: Some(format!("{endpoint}/api/v2")),
            api_v3: Some(format!("{endpoint}/api/v3")),
            ..EnvironmentEndpoints::default()
        },
    );
    let app = StudioServer::new(
        StudioServerConfig::new("test").with_attached_environments(vec![environment]),
    )
    .router();
    let mut actual = String::new();
    for (method, suffix) in [
        ("GET", ""),
        ("GET", "/rpc/api/v2/getMasterchainInfo"),
        ("POST", "/stop"),
        ("POST", "/restart"),
        ("DELETE", ""),
    ] {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(format!("/api/v1/environments/attached-market{suffix}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), 100_000).await.unwrap();
        let body = if suffix.is_empty() && method == "GET" {
            let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            format!(
                "lifecycle={} chain={} wallets={} control={}",
                json["lifecycle"],
                json["network"]["chainId"],
                json["capabilities"]
                    .as_array()
                    .unwrap()
                    .contains(&serde_json::json!("wallets")),
                json["capabilities"]
                    .as_array()
                    .unwrap()
                    .contains(&serde_json::json!("controlApi"))
            )
        } else {
            String::from_utf8(bytes.to_vec()).unwrap()
        };
        writeln!(actual, "{method} {suffix}: {status}\n{body}").unwrap();
    }
    upstream.abort();
    expect![[r#"GET : 200 OK
lifecycle="external" chain=-3 wallets=true control=false
GET /rpc/api/v2/getMasterchainInfo: 200 OK
existing genesis
POST /stop: 409 Conflict
{"error":{"code":"environment_lifecycle_unavailable","message":"Existing market is an external environment and cannot be stopped by Studio"}}
POST /restart: 409 Conflict
{"error":{"code":"environment_lifecycle_unavailable","message":"Existing market is an external environment and cannot be restarted by Studio"}}
DELETE : 409 Conflict
{"error":{"code":"environment_lifecycle_unavailable","message":"Existing market is an external environment and cannot be deleted by Studio"}}
"#]].assert_eq(&actual);
}
