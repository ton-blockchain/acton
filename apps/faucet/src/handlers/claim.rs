use crate::antifraud::subject;
use crate::app::AppState;
use crate::auth::github::FaucetTier;
use crate::blockchain::address::{AddressValidationError, parse_testnet_address};
use crate::handlers::{auth, challenge};
use crate::middlewares::ClientContext;
use apalis::prelude::TaskSink;
use axum::{
    Extension, Json,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use faucet_valkey::{AmountWindowDecision, AntifraudModule, SuccessfulClaimWindowDecision};
use real::RealIp;
use serde::{Deserialize, Serialize};
use tracing::{error, info, warn};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub(crate) struct CreateClaim {
    pub(crate) request_id: String,
    pub(crate) address: String,
    pub(crate) challenge: String,
    pub(crate) nonce: u64,
    pub(crate) client_ip: std::net::IpAddr,
    pub(crate) device_uid: String,
    pub(crate) client_kind: String,
    #[serde(default)]
    pub(crate) github_user_id: Option<u64>,
    #[serde(default)]
    pub(crate) tier: FaucetTier,
    #[serde(default)]
    pub(crate) max_requests: u32,
    #[serde(default)]
    pub(crate) client_window_subject: Option<String>,
    #[serde(default)]
    pub(crate) device_window_subject: Option<String>,
    #[serde(default)]
    pub(crate) subnet_amount_window_subject: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub(super) struct CreateClaimRequest {
    address: String,
    challenge: String,
    nonce: u64,
    version: u32,
}

#[derive(Serialize, ToSchema)]
pub(super) struct ClaimResponse {
    message: &'static str,
}

#[derive(Serialize)]
pub(super) struct ErrorResponse {
    error: &'static str,
}

type ClaimResult = Result<(StatusCode, Json<ClaimResponse>), (StatusCode, Json<ErrorResponse>)>;
type ClaimLimitResult = Result<(), (StatusCode, Json<ErrorResponse>)>;

//noinspection RsLiveness
#[axum::debug_handler]
#[utoipa::path(
    post,
    path = "/claim",
    params(
        ("Authorization" = Option<String>, Header, description = "Optional GitHub session token as Bearer <token>"),
        ("x-device-uid" = String, Header, description = "Stable client device identifier"),
        ("x-acton-client" = Option<String>, Header, description = "Actonscan client version; required unless User-Agent starts with acton/")
    ),
    request_body = CreateClaimRequest,
    responses(
        (status = 200, description = "Claim accepted for asynchronous processing", body = ClaimResponse),
        (status = 400, description = "Invalid request, challenge, proof-of-work solution, or client headers", body = auth::ErrorResponse),
        (status = 401, description = "Invalid or expired GitHub session", body = auth::ErrorResponse),
        (status = 429, description = "Faucet request or amount limit exceeded", body = auth::ErrorResponse),
        (status = 500, description = "Failed to validate or queue the claim", body = auth::ErrorResponse),
        (status = 503, description = "Faucet is read-only, PoW is disabled, or a dependency is unavailable", body = auth::ErrorResponse)
    ),
    tag = "faucet"
)]
pub(super) async fn create_claim(
    State(mut state): State<AppState>,
    Extension(request_id): Extension<Uuid>,
    Extension(client): Extension<ClientContext>,
    Extension(client_ip): Extension<RealIp>,
    headers: HeaderMap,
    Json(payload): Json<CreateClaimRequest>,
) -> ClaimResult {
    let raw_address = parse_testnet_address(&payload.address).map(|address| address.to_string());

    info!(
        address = %payload.address,
        raw_address = raw_address.as_deref().ok(),
        client_ip = %client_ip.ip(),
        device_uid = %client.device_uid,
        client = %client.client_kind,
        "Received faucet claim request"
    );

    let address = match raw_address {
        Ok(address) => address,
        Err(AddressValidationError::Invalid) => {
            return Err(bad_request("Invalid TON address"));
        }
        Err(AddressValidationError::Mainnet) => {
            return Err(bad_request("Testnet TON address required"));
        }
    };

    if !state.pow.can_process_version(payload.version) {
        return Err(bad_request("Unsupported challenge version"));
    }

    let challenge_key = challenge::challenge_key(&payload.challenge);
    let encoded_context = state
        .valkey
        .get_ephemeral(&challenge_key)
        .await
        .map_err(|err| {
            error!(address = %address, error = ?err, "Failed to load challenge");
            response_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to load challenge",
            )
        })?
        .ok_or_else(|| bad_request("Invalid or expired challenge"))?;
    let challenge_context: challenge::ChallengeContext = serde_json::from_str(&encoded_context)
        .map_err(|err| {
            error!(address = %address, error = ?err, "Failed to decode challenge");
            response_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to decode challenge",
            )
        })?;

    if challenge_context.version != payload.version {
        return Err(bad_request("Invalid challenge version"));
    }
    let identity = auth::optional_identity(&state, &headers, &client)
        .await
        .map_err(|(status, _)| response_error(status, "Invalid or expired GitHub session"))?;
    let github_user_id = identity.as_ref().map(|identity| identity.github_user_id);
    let tier = identity
        .as_ref()
        .map(|identity| identity.tier)
        .unwrap_or(FaucetTier::Guest);
    let max_requests = auth::effective_max_requests(&state, identity.as_ref());
    if !challenge_context.matches_claim(
        &address,
        &client.device_uid,
        github_user_id,
        tier,
        max_requests,
    ) {
        return Err(bad_request("Challenge authorization does not match claim"));
    }

    if !state.pow.verify(&payload.challenge, payload.nonce) {
        return Err(bad_request("Invalid PoW solution"));
    }

    check_successful_claim_window(&state, &address, &address, max_requests).await?;
    let client_window_subject = subject::client_ip(client_ip.ip());
    let device_window_subject = subject::device_uid(&client.device_uid);
    if let Some(github_user_id) = github_user_id {
        check_successful_claim_window(
            &state,
            &address,
            &subject::github(github_user_id),
            max_requests,
        )
        .await?;
    }
    check_successful_claim_window(&state, &address, &device_window_subject, max_requests).await?;
    if tier == FaucetTier::Guest {
        check_successful_claim_window(
            &state,
            &address,
            &client_window_subject,
            state.config.antifraud.successful_claim_window.max_requests,
        )
        .await?;
    }

    let subnet_amount_window_subject =
        check_subnet_amount_window(&state, &address, client_ip.ip()).await?;

    let consumed_context = state
        .valkey
        .take_capped_ephemeral(challenge::POW_CHALLENGE_INDEX_KEY, &challenge_key)
        .await
        .map_err(|err| {
            error!(address = %address, error = ?err, "Failed to consume challenge");
            response_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to consume challenge",
            )
        })?;
    if consumed_context.as_deref() != Some(encoded_context.as_str()) {
        return Err(bad_request("Invalid or expired challenge"));
    }

    state
        .storage
        .push(CreateClaim {
            request_id: request_id.to_string(),
            address: address.clone(),
            challenge: payload.challenge,
            nonce: payload.nonce,
            client_ip: client_ip.ip(),
            device_uid: client.device_uid.clone(),
            client_kind: client.client_kind.as_str().to_owned(),
            github_user_id,
            tier,
            max_requests,
            client_window_subject: Some(client_window_subject),
            device_window_subject: Some(device_window_subject),
            subnet_amount_window_subject,
        })
        .await
        .map_err(|err| {
            error!(address = %address, error = ?err, "Failed to queue claim");
            response_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to queue claim")
        })?;

    Ok((
        StatusCode::OK,
        Json(ClaimResponse {
            message: "Your claim has been queued. It will be processed soon.",
        }),
    ))
}

async fn check_subnet_amount_window(
    state: &AppState,
    address: &str,
    client_ip: std::net::IpAddr,
) -> Result<Option<String>, (StatusCode, Json<ErrorResponse>)> {
    let Some(window) = state.antifraud.subnet_amount_window() else {
        return Ok(None);
    };
    let amount = state.config.faucet.amount;
    let subject = subject::client_subnet(client_ip, window.ipv4_prefix_length);

    if let Err(err) = state.antifraud.check_subnet_amount_window_transfer(amount) {
        error!(
            module = AntifraudModule::SubnetAmountWindow.name(),
            reason = "claim-amount-exceeds-window-limit",
            address,
            subject,
            amount,
            max_amount = window.max_amount,
            error = ?err,
            "Antifraud module triggered"
        );
        state
            .record_antifraud_trigger(AntifraudModule::SubnetAmountWindow, address)
            .await;
        return Err(response_error(
            StatusCode::TOO_MANY_REQUESTS,
            "Subnet amount limit exceeded",
        ));
    }

    match state
        .valkey
        .check_subnet_amount_window(&subject, amount, window.max_amount, window.window_seconds)
        .await
    {
        Ok(AmountWindowDecision::Allowed {
            current,
            attempted,
            max,
            window_seconds,
        }) => {
            info!(
                subject,
                current_sent_nanocoins = current,
                attempted_amount = attempted,
                max_amount = max,
                window_seconds,
                "Subnet amount sliding window checked"
            );
            Ok(Some(subject))
        }
        Ok(AmountWindowDecision::Limited {
            current,
            attempted,
            max,
            window_seconds,
            retry_after_ms,
        }) => {
            warn!(
                module = AntifraudModule::SubnetAmountWindow.name(),
                reason = "subnet-amount-window-limit-reached",
                address,
                subject,
                current_sent_nanocoins = current,
                attempted_amount = attempted,
                max_amount = max,
                window_seconds,
                retry_after_ms,
                "Antifraud module triggered"
            );
            state
                .record_antifraud_trigger(AntifraudModule::SubnetAmountWindow, address)
                .await;
            Err(response_error(
                StatusCode::TOO_MANY_REQUESTS,
                "Subnet amount limit exceeded",
            ))
        }
        Err(err) => {
            error!(
                subject,
                error = ?err,
                "Failed to check subnet amount window"
            );
            Err(response_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to check subnet amount limit",
            ))
        }
    }
}

// TODO: сделать по другому
async fn check_successful_claim_window(
    state: &AppState,
    address: &str,
    subject: &str,
    max_requests: u32,
) -> ClaimLimitResult {
    let Some(window) = state.antifraud.successful_claim_window() else {
        return Ok(());
    };

    match state
        .valkey
        .check_successful_claim_window(subject, max_requests, window.window_seconds)
        .await
    {
        Ok(SuccessfulClaimWindowDecision::Allowed {
            current,
            max,
            window_seconds,
        }) => {
            info!(
                subject,
                successful_claims = current,
                max_requests = max,
                window_seconds,
                "Successful claim window checked"
            );
            Ok(())
        }
        Ok(SuccessfulClaimWindowDecision::Limited {
            current,
            max,
            window_seconds,
            retry_after_ms,
        }) => {
            warn!(
                module = AntifraudModule::SuccessfulClaimWindow.name(),
                reason = "successful-claim-window-limit-reached",
                address,
                subject,
                successful_claims = current,
                max_requests = max,
                window_seconds,
                retry_after_ms,
                "Antifraud module triggered"
            );
            state
                .record_antifraud_trigger(AntifraudModule::SuccessfulClaimWindow, address)
                .await;
            Err(response_error(
                StatusCode::TOO_MANY_REQUESTS,
                "Successful claim limit exceeded",
            ))
        }
        Err(err) => {
            error!(
                subject,
                error = ?err,
                "Failed to check successful claim window"
            );
            Err(response_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to check claim limit",
            ))
        }
    }
}

fn bad_request(error: &'static str) -> (StatusCode, Json<ErrorResponse>) {
    response_error(StatusCode::BAD_REQUEST, error)
}

fn response_error(status: StatusCode, error: &'static str) -> (StatusCode, Json<ErrorResponse>) {
    (status, Json(ErrorResponse { error }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{CreateClaim, CreateClaimRequest, FaucetTier};

    #[test]
    fn deserializes_challenge_version() {
        let request: CreateClaimRequest = serde_json::from_value(json!({
            "address": "UQAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAJKZ",
            "challenge": "challenge",
            "nonce": 42,
            "version": 1,
        }))
        .unwrap();

        assert_eq!(
            request.address,
            "UQAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAJKZ"
        );
        assert_eq!(request.challenge, "challenge");
        assert_eq!(request.nonce, 42);
        assert_eq!(request.version, 1);
    }

    #[test]
    fn keeps_queued_claims_from_before_github_limits_compatible() {
        let claim: CreateClaim = serde_json::from_value(json!({
            "request_id": "00000000-0000-4000-8000-000000000001",
            "address": "0:abc",
            "challenge": "challenge",
            "nonce": 42,
            "client_ip": "192.0.2.1",
            "device_uid": "00000000000000000000000000000000",
            "client_kind": "test-client",
        }))
        .unwrap();

        assert_eq!(claim.github_user_id, None);
        assert_eq!(
            claim.client_ip,
            "192.0.2.1".parse::<std::net::IpAddr>().unwrap()
        );
        assert_eq!(claim.device_uid, "00000000000000000000000000000000");
        assert_eq!(claim.client_kind, "test-client");
        assert_eq!(claim.request_id, "00000000-0000-4000-8000-000000000001");
        assert_eq!(claim.tier, FaucetTier::Guest);
        assert_eq!(claim.max_requests, 0);
        assert_eq!(claim.client_window_subject, None);
        assert_eq!(claim.device_window_subject, None);
        assert_eq!(claim.subnet_amount_window_subject, None);
    }
}
