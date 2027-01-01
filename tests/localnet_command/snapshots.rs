//! Snapshot commands discover services automatically and reap only their own children.

use super::{Service, acton, api_listener, cli};
use expect_test::expect;
use serde_json::json;
use std::{process::Stdio, time::Duration};
use tokio::process::Command;

#[tokio::test]
async fn restores_a_five_port_network_in_a_mixed_catalog() -> anyhow::Result<()> {
    let mut service = Service::start(false).await;
    let client = service.client().await;
    let ports = service.network.network.config.ports();
    let v2 = api_listener(ports.api_v2).await;
    let v3 = api_listener(ports.api_v3).await;
    let state = service.state();
    cli(&state, &["start", "integration"]).await;
    let snapshot = cli(&state, &["snapshot", "integration", "create", "Baseline"]).await;
    let id = snapshot["result"]["id"].as_str().expect("snapshot ID");
    service.stop(&client).await;

    // Acton 1.2.1 stored the same snapshot bundles and Docker identity, but
    // network.json had five bindings and no custom genesis configuration.
    let directory = &service.network.path;
    let runtime = std::fs::read(directory.join("runtime.json"))?;
    let path = directory.join("network.json");
    let mut legacy: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    legacy["config"].as_object_mut().unwrap().remove("genesis");
    legacy["config"]["ports"]
        .as_object_mut()
        .unwrap()
        .remove("liteserver");
    legacy["endpoints"]
        .as_object_mut()
        .unwrap()
        .remove("liteserver");
    std::fs::remove_file(directory.join("genesis.toml"))?;
    std::fs::write(&path, serde_json::to_vec(&legacy)?)?;

    let new = cli(&state, &["create", "new"]).await;
    let listed = cli(&state, &["list"]).await;
    let status = cli(&state, &["status", "new"]).await;
    let restored = cli(&state, &["snapshot", "integration", "restore", id, "--yes"]).await;
    let saved = cli(&state, &["status", "integration"]).await;
    let compose = std::fs::read_to_string(directory.join("compose.yaml"))?;
    let runtime_preserved = std::fs::read(directory.join("runtime.json"))? == runtime;

    v2.abort();
    v3.abort();
    let _ = tokio::join!(v2, v3);
    drop(service);

    let legacy_publishes_liteserver =
        compose.contains(":18004") || compose.contains("LOCALTON_HOST_LITESERVER_PORT");
    let new_liteserver = new["config"]["ports"]["liteserver"].is_number()
        && status["endpoints"]["liteserver"].is_string();
    expect![[r#"
        {
          "legacyEndpointsPreserved": true,
          "legacyPortsPreserved": true,
          "legacyPublishesLiteServer": false,
          "networks": 2,
          "newLiteServer": true,
          "restored": "completed",
          "runtimePreserved": true,
          "snapshot": "Baseline"
        }"#]]
    .assert_eq(&serde_json::to_string_pretty(&json!({
        "legacyEndpointsPreserved": saved["endpoints"] == legacy["endpoints"],
        "legacyPortsPreserved": saved["config"]["ports"] == legacy["config"]["ports"],
        "legacyPublishesLiteServer": legacy_publishes_liteserver,
        "networks": listed.as_array().unwrap().len(),
        "newLiteServer": new_liteserver,
        "restored": restored["status"],
        "runtimePreserved": runtime_preserved,
        "snapshot": restored["result"]["name"],
    }))?);
    Ok(())
}

#[tokio::test]
async fn stopped_snapshots_manage_their_service_and_cleanup_after_errors() {
    let mut service = Service::start(false).await;
    let client = service.client().await;
    let v2 = api_listener(service.network.network.config.port_base + 2).await;
    let v3 = api_listener(service.network.network.config.port_base + 3).await;
    cli(&service.state(), &["start", "integration"]).await;
    service.stop(&client).await;

    let help = Command::from(acton(service.root.path(), &["--help"]))
        .output()
        .await
        .expect("CLI help");
    let help = String::from_utf8(help.stdout).expect("UTF-8 help");
    let descriptor = service.network.path.join("service.json");
    let mut cleanup = Vec::new();

    let empty = cli(&service.state(), &["snapshot", "integration", "list"]).await;
    cleanup.push(!descriptor.exists());
    let created = cli(
        &service.state(),
        &["snapshot", "integration", "create", "Baseline"],
    )
    .await;
    cleanup.push(!descriptor.exists());
    let id = created["result"]["id"].as_str().expect("snapshot ID");
    let listed = cli(&service.state(), &["snapshot", "integration", "list"]).await;
    cleanup.push(!descriptor.exists());

    // Full restore starts the APIs to rebuild indexing. Closing the temporary
    // service afterwards returns the network to its stopped lifecycle.
    let restored = cli(
        &service.state(),
        &["snapshot", "integration", "restore", id, "--yes"],
    )
    .await;
    cleanup.push(!descriptor.exists());

    // An operation failure must still reap the service and preserve the saved snapshot.
    let failed = Command::from(acton(
        service.root.path(),
        &[
            "snapshot",
            "integration",
            "restore",
            "missing",
            "--yes",
            "--json",
        ],
    ))
    .output()
    .await
    .expect("failed restore output");
    cleanup.push(!descriptor.exists());

    let deleted = cli(
        &service.state(),
        &["snapshot", "integration", "delete", id, "--yes"],
    )
    .await;
    cleanup.push(!descriptor.exists());
    let remaining = cli(&service.state(), &["snapshot", "integration", "list"]).await;
    cleanup.push(!descriptor.exists());
    let status = cli(&service.state(), &["status", "integration"]).await;
    let events =
        std::fs::read_to_string(service.root.path().join("events")).expect("Docker events");

    expect![[r#"
        {
          "cleanup": [
            true,
            true,
            true,
            true,
            true,
            true,
            true
          ],
          "created": "completed",
          "deleted": "completed",
          "empty": [],
          "failedRestore": true,
          "listed": "Baseline",
          "networkStarts": 2,
          "remaining": [],
          "restored": "completed",
          "serveVisible": false,
          "status": "stopped"
        }"#]]
    .assert_eq(
        &serde_json::to_string_pretty(&json!({
            "cleanup": cleanup,
            "created": created["status"],
            "deleted": deleted["status"],
            "empty": empty,
            "failedRestore": !failed.status.success(),
            "listed": listed[0]["name"],
            "networkStarts": events.lines().filter(|line| *line == "up").count(),
            "remaining": remaining,
            "restored": restored["status"],
            "serveVisible": help.lines().any(|line| line.split_whitespace().next() == Some("serve")),
            "status": status["status"],
        }))
        .expect("snapshot lifecycle summary"),
    );

    v2.abort();
    v3.abort();
    let _ = tokio::join!(v2, v3);

    drop(service);
}

#[tokio::test]
async fn interrupted_snapshot_finishes_its_archive_and_closes_the_temporary_service() {
    let mut service = Service::start(false).await;
    let client = service.client().await;
    service.stop(&client).await;
    let hold = service.root.path().join("hold-snapshot");
    std::fs::write(&hold, "").expect("hold archive creation");

    let mut command = Command::from(acton(
        service.root.path(),
        &["snapshot", "integration", "create", "Interrupted", "--json"],
    ))
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .kill_on_drop(true)
    .spawn()
    .expect("snapshot command");

    tokio::time::timeout(Duration::from_secs(20), async {
        while !service.root.path().join("snapshot-entered").exists() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("archive creation started");

    Command::new("kill")
        .args(["-INT", &command.id().expect("snapshot CLI PID").to_string()])
        .status()
        .await
        .expect("interrupt owned snapshot command");
    std::fs::remove_file(hold).expect("allow archive creation to finish");

    let status = tokio::time::timeout(Duration::from_secs(20), command.wait())
        .await
        .expect("snapshot cleanup deadline")
        .expect("snapshot CLI exit");
    let service_closed = !service.network.path.join("service.json").exists();
    let snapshots = cli(&service.state(), &["snapshot", "integration", "list"]).await;
    drop(service);

    expect![[r#"{"archive":"Interrupted","serviceClosed":true,"success":true}"#]].assert_eq(
        &json!({
            "archive": snapshots[0]["name"],
            "serviceClosed": service_closed,
            "success": status.success(),
        })
        .to_string(),
    );
}
