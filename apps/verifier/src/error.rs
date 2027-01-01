use axum::{
    Json,
    extract::multipart::MultipartError,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use utoipa::ToSchema;

use crate::{
    blockchain::BlockchainError, compilers::CompilerError, config::TonNetwork,
    payment::PaymentError, registry::RegistryError, registry_index::VerificationIndexError,
    source_bundle::SourceBundleError, source_storage::SourceStorageError,
    verification::VerificationError,
};

const INTERNAL_ERROR_MESSAGE: &str = "internal verifier error";
const RETRYABLE_SOURCE_STORAGE_ERROR: &str =
    "verification_retryable: source storage is temporarily unavailable";
const READ_ONLY_ERROR: &str = "verifier_read_only: verification of new contracts is disabled";

#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    message: String,
    expose_message: bool,
    public_fallback: &'static str,
    payment_retryable: bool,
    code_hash_matches: Option<Vec<CodeHashMatch>>,
    code_hash: Option<String>,
}

impl ApiError {
    pub const fn bad_request(message: String) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message,
            expose_message: true,
            public_fallback: INTERNAL_ERROR_MESSAGE,
            payment_retryable: false,
            code_hash_matches: None,
            code_hash: None,
        }
    }

    pub const fn payload_too_large(message: String) -> Self {
        Self {
            status: StatusCode::PAYLOAD_TOO_LARGE,
            message,
            expose_message: true,
            public_fallback: INTERNAL_ERROR_MESSAGE,
            payment_retryable: false,
            code_hash_matches: None,
            code_hash: None,
        }
    }

    const fn forbidden(message: String) -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            message,
            expose_message: true,
            public_fallback: INTERNAL_ERROR_MESSAGE,
            payment_retryable: false,
            code_hash_matches: None,
            code_hash: None,
        }
    }

    const fn hidden_bad_gateway(message: String) -> Self {
        Self {
            status: StatusCode::BAD_GATEWAY,
            message,
            expose_message: false,
            public_fallback: INTERNAL_ERROR_MESSAGE,
            payment_retryable: false,
            code_hash_matches: None,
            code_hash: None,
        }
    }

    pub(crate) const fn internal(message: String) -> Self {
        Self::hidden_bad_gateway(message)
    }

    const fn retryable_source_storage(message: String) -> Self {
        Self {
            status: StatusCode::BAD_GATEWAY,
            message,
            expose_message: false,
            public_fallback: RETRYABLE_SOURCE_STORAGE_ERROR,
            payment_retryable: true,
            code_hash_matches: None,
            code_hash: None,
        }
    }

    pub const fn unauthorized(message: String) -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            message,
            expose_message: true,
            public_fallback: INTERNAL_ERROR_MESSAGE,
            payment_retryable: false,
            code_hash_matches: None,
            code_hash: None,
        }
    }

    pub const fn payment_required(message: String) -> Self {
        Self {
            status: StatusCode::PAYMENT_REQUIRED,
            message,
            expose_message: true,
            public_fallback: INTERNAL_ERROR_MESSAGE,
            payment_retryable: false,
            code_hash_matches: None,
            code_hash: None,
        }
    }

    pub const fn conflict(message: String) -> Self {
        Self {
            status: StatusCode::CONFLICT,
            message,
            expose_message: true,
            public_fallback: INTERNAL_ERROR_MESSAGE,
            payment_retryable: false,
            code_hash_matches: None,
            code_hash: None,
        }
    }

    pub const fn service_unavailable(message: String) -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            message,
            expose_message: true,
            public_fallback: INTERNAL_ERROR_MESSAGE,
            payment_retryable: false,
            code_hash_matches: None,
            code_hash: None,
        }
    }

    pub fn read_only() -> Self {
        Self::service_unavailable(READ_ONLY_ERROR.to_owned())
    }

    /// Maps registry failures for ticket and verification requests.
    pub(crate) fn from_registry_write(err: RegistryError) -> Self {
        match err {
            RegistryError::CodeHashBlocked { ref code_hash } => {
                Self::forbidden(err.to_string()).with_code_hash(code_hash)
            }
            err => Self::from(err),
        }
    }

    #[must_use]
    pub const fn is_payment_retryable(&self) -> bool {
        self.payment_retryable
    }

    #[must_use]
    pub(crate) fn with_code_hash(mut self, code_hash: &str) -> Self {
        self.code_hash = Some(code_hash.to_owned());
        self
    }

    pub const fn not_found(message: String) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message,
            expose_message: true,
            public_fallback: INTERNAL_ERROR_MESSAGE,
            payment_retryable: false,
            code_hash_matches: None,
            code_hash: None,
        }
    }

    fn ambiguous_address(
        address: &str,
        mainnet_code_hash: String,
        testnet_code_hash: String,
    ) -> Self {
        Self {
            status: StatusCode::CONFLICT,
            message: format!("address {address} has code_hash on both TON mainnet and testnet"),
            expose_message: true,
            public_fallback: INTERNAL_ERROR_MESSAGE,
            payment_retryable: false,
            code_hash_matches: Some(vec![
                CodeHashMatch {
                    network: TonNetwork::Mainnet,
                    code_hash: mainnet_code_hash,
                },
                CodeHashMatch {
                    network: TonNetwork::Testnet,
                    code_hash: testnet_code_hash,
                },
            ]),
            code_hash: None,
        }
    }
}

impl From<VerificationError> for ApiError {
    fn from(err: VerificationError) -> Self {
        match err {
            VerificationError::CodeHashNotFound { .. } => Self::not_found(err.to_string()),
            VerificationError::Blockchain(BlockchainError::AddressFoundOnBothNetworks {
                address,
                mainnet_code_hash,
                testnet_code_hash,
            }) => Self::ambiguous_address(&address, mainnet_code_hash, testnet_code_hash),
            VerificationError::Blockchain(blockchain_err) => {
                Self::hidden_bad_gateway(blockchain_err.to_string())
            }
            err => Self::bad_request(err.to_string()),
        }
    }
}

impl From<MultipartError> for ApiError {
    fn from(err: MultipartError) -> Self {
        let status = err.status();
        let message = err.body_text();
        if status == StatusCode::PAYLOAD_TOO_LARGE {
            Self::payload_too_large(message)
        } else {
            Self::bad_request(message)
        }
    }
}

impl From<CompilerError> for ApiError {
    fn from(err: CompilerError) -> Self {
        match err {
            CompilerError::Disabled { .. } => Self::forbidden(err.to_string()),
            CompilerError::CompileFailed(message) => Self::bad_request(message),
            err => Self::hidden_bad_gateway(err.to_string()),
        }
    }
}

impl From<RegistryError> for ApiError {
    fn from(err: RegistryError) -> Self {
        match err {
            RegistryError::CodeHashBlocked { ref code_hash } => {
                Self::not_found(err.to_string()).with_code_hash(code_hash)
            }
            RegistryError::SourceStorage(err)
            | RegistryError::VerificationIndex(VerificationIndexError::SourceStorage(err)) => {
                Self::from(err)
            }
            err => Self::hidden_bad_gateway(err.to_string()),
        }
    }
}

impl From<SourceBundleError> for ApiError {
    fn from(err: SourceBundleError) -> Self {
        Self::bad_request(err.to_string())
    }
}

impl From<SourceStorageError> for ApiError {
    fn from(err: SourceStorageError) -> Self {
        let retryable = source_storage_error_is_payment_retryable(&err);
        let message = err.to_string();
        if retryable {
            Self::retryable_source_storage(message)
        } else {
            Self::hidden_bad_gateway(message)
        }
    }
}

fn source_storage_error_is_payment_retryable(err: &SourceStorageError) -> bool {
    match err {
        SourceStorageError::CreateDir { .. }
        | SourceStorageError::WriteFile { .. }
        | SourceStorageError::RemoveDir { .. }
        | SourceStorageError::ReadDir { .. }
        | SourceStorageError::ReadFile { .. } => true,
        SourceStorageError::Git { command, .. } | SourceStorageError::GitSpawn { command, .. } => {
            command.starts_with("git push ")
        }
        SourceStorageError::MissingConfig(_)
        | SourceStorageError::InvalidCodeHash
        | SourceStorageError::InvalidPath { .. }
        | SourceStorageError::ReadFileUtf8 { .. }
        | SourceStorageError::SerializeManifest(_)
        | SourceStorageError::DeserializeManifest { .. }
        | SourceStorageError::FileHashMismatch { .. }
        | SourceStorageError::UnpreparedSourceRepository { .. }
        | SourceStorageError::DirtySourceRepository { .. }
        | SourceStorageError::GitOutputUtf8 { .. }
        | SourceStorageError::DetachedHead
        | SourceStorageError::CleanupFailed { .. }
        | SourceStorageError::Operation(_) => false,
    }
}

fn should_log_rejection(status: StatusCode, code_hash: Option<&str>) -> bool {
    if matches!(status, StatusCode::NOT_FOUND | StatusCode::CONFLICT) {
        return false;
    }

    if status == StatusCode::BAD_REQUEST && code_hash.is_none() {
        return false;
    }

    true
}

impl From<PaymentError> for ApiError {
    fn from(err: PaymentError) -> Self {
        match err {
            PaymentError::RecoveryInProgress => Self::service_unavailable(err.to_string()),
            PaymentError::AlreadyUsed | PaymentError::InProgress => Self::conflict(err.to_string()),
            PaymentError::TransactionNotFound
            | PaymentError::InvalidTransaction
            | PaymentError::MissingAmount
            | PaymentError::InsufficientAmount { .. }
            | PaymentError::CodeHashMismatch => Self::payment_required(err.to_string()),
            _ => Self::hidden_bad_gateway(err.to_string()),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let Self {
            status,
            message,
            expose_message,
            public_fallback,
            payment_retryable: _,
            code_hash_matches,
            code_hash,
        } = self;
        let (message, code_hash_matches) = if expose_message {
            if should_log_rejection(status, code_hash.as_deref()) {
                tracing::warn!(
                    status = %status,
                    code_hash = %code_hash.as_deref().unwrap_or("<unknown>"),
                    error = %message,
                    "verifier operation rejected"
                );
            }
            (message, code_hash_matches)
        } else {
            tracing::error!(
                status = %status,
                code_hash = %code_hash.as_deref().unwrap_or("<unknown>"),
                error = %message,
                "verifier operation failed"
            );
            (public_fallback.to_owned(), None)
        };

        (
            status,
            Json(ErrorResponse {
                error: message,
                matches: code_hash_matches,
            }),
        )
            .into_response()
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorResponse {
    pub error: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matches: Option<Vec<CodeHashMatch>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CodeHashMatch {
    pub network: TonNetwork,
    pub code_hash: String,
}

#[cfg(test)]
mod tests {
    use std::{
        io::{self, Write},
        path::PathBuf,
        sync::{Arc, Mutex},
    };

    use axum::body::{Body, to_bytes};
    use tracing_subscriber::fmt::MakeWriter;

    use super::*;

    #[derive(Clone, Default)]
    struct LogBuffer(Arc<Mutex<Vec<u8>>>);

    struct LogWriter(Arc<Mutex<Vec<u8>>>);

    impl Write for LogWriter {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0
                .lock()
                .expect("log buffer mutex should not be poisoned")
                .write(bytes)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl<'a> MakeWriter<'a> for LogBuffer {
        type Writer = LogWriter;

        fn make_writer(&'a self) -> Self::Writer {
            LogWriter(Arc::clone(&self.0))
        }
    }

    impl LogBuffer {
        fn content(&self) -> String {
            String::from_utf8(
                self.0
                    .lock()
                    .expect("log buffer mutex should not be poisoned")
                    .clone(),
            )
            .expect("log output should be UTF-8")
        }
    }

    async fn response_body(response: Response<Body>) -> String {
        let bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("response body should be readable");
        String::from_utf8(bytes.to_vec()).expect("response body should be UTF-8")
    }

    fn git_errors(secret: &str) -> [SourceStorageError; 3] {
        let invalid_utf8 =
            String::from_utf8(vec![0xff]).expect_err("invalid UTF-8 fixture should fail to decode");
        [
            SourceStorageError::Git {
                command: format!("git push https://user:{secret}@example.com/repository.git main"),
                status: "exit status: 1".to_owned(),
                stderr: "authentication failed".to_owned(),
            },
            SourceStorageError::GitSpawn {
                command: format!("git push https://user:{secret}@example.com/repository.git main"),
                source: io::Error::other(secret.to_owned()),
            },
            SourceStorageError::GitOutputUtf8 {
                command: format!("git show https://user:{secret}@example.com/repository.git"),
                source: invalid_utf8,
            },
        ]
    }

    #[tokio::test]
    async fn transient_source_storage_errors_are_retryable_without_exposing_details() {
        let secret = "secret-token";

        for error in git_errors(secret).into_iter().take(2) {
            let error = ApiError::from(error);
            assert!(error.is_payment_retryable());
            let response = error.into_response();
            assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
            let body = response_body(response).await;
            assert_eq!(
                body,
                r#"{"error":"verification_retryable: source storage is temporarily unavailable"}"#
            );
            assert!(!body.contains(secret));
        }
    }

    #[tokio::test]
    async fn stringified_git_error_details_are_not_returned_to_client() {
        let secret = "secret-token";

        for error in git_errors(secret) {
            let error = SourceStorageError::UnpreparedSourceRepository {
                path: PathBuf::from("source-repository"),
                message: error.to_string(),
            };
            let error = ApiError::from(error);
            assert!(!error.is_payment_retryable());
            let response = error.into_response();
            assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
            let body = response_body(response).await;
            assert_eq!(body, r#"{"error":"internal verifier error"}"#);
            assert!(!body.contains(secret));
        }
    }

    #[tokio::test]
    async fn ordinary_unprepared_repository_message_is_not_returned_to_client() {
        let message = "root commit must contain only `.gitattributes`";
        let error = SourceStorageError::UnpreparedSourceRepository {
            path: PathBuf::from("source-repository"),
            message: message.to_owned(),
        };
        let error = ApiError::from(error);
        assert!(!error.is_payment_retryable());
        let response = error.into_response();

        assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
        let body = response_body(response).await;
        assert_eq!(body, r#"{"error":"internal verifier error"}"#);
        assert!(!body.contains(message));
    }

    #[tokio::test]
    async fn deterministic_source_storage_error_is_not_payment_retryable() {
        let secret = "invalid-storage-path-detail";
        let error = ApiError::from(SourceStorageError::InvalidPath {
            path: PathBuf::from("source-repository"),
            message: secret.to_owned(),
        });
        assert!(!error.is_payment_retryable());

        let response = error.into_response();
        assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
        let body = response_body(response).await;
        assert_eq!(body, r#"{"error":"internal verifier error"}"#);
        assert!(!body.contains(secret));
    }

    #[tokio::test]
    async fn wrapped_git_error_details_are_not_returned_to_client() {
        let secret = "secret-token";
        let git_error = || SourceStorageError::Git {
            command: format!("git push https://user:{secret}@example.com/repository.git main"),
            status: "exit status: 1".to_owned(),
            stderr: "authentication failed".to_owned(),
        };
        let errors = [
            RegistryError::SourceStorage(git_error()),
            RegistryError::VerificationIndex(VerificationIndexError::SourceStorage(git_error())),
        ];

        for error in errors {
            let error = ApiError::from(error);
            assert!(error.is_payment_retryable());
            let response = error.into_response();
            assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
            let body = response_body(response).await;
            assert_eq!(
                body,
                r#"{"error":"verification_retryable: source storage is temporarily unavailable"}"#
            );
            assert!(!body.contains(secret));
        }
    }

    #[tokio::test]
    async fn compiler_server_error_is_hidden_and_not_payment_retryable() {
        let error = ApiError::from(CompilerError::Timeout { timeout_ms: 5_000 });
        assert!(!error.is_payment_retryable());

        let response = error.into_response();
        assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
        assert_eq!(
            response_body(response).await,
            r#"{"error":"internal verifier error"}"#
        );
    }

    #[tokio::test]
    async fn address_found_on_both_networks_is_an_exposed_conflict() {
        let logs = LogBuffer::default();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .without_time()
            .with_writer(logs.clone())
            .finish();
        let error = VerificationError::from(BlockchainError::AddressFoundOnBothNetworks {
            address: "EQduplicate".to_owned(),
            mainnet_code_hash: "a".repeat(64),
            testnet_code_hash: "b".repeat(64),
        });
        let response =
            tracing::subscriber::with_default(subscriber, || ApiError::from(error).into_response());

        assert_eq!(response.status(), StatusCode::CONFLICT);
        assert_eq!(
            response_body(response).await,
            format!(
                r#"{{"error":"address EQduplicate has code_hash on both TON mainnet and testnet","matches":[{{"network":"mainnet","code_hash":"{}"}},{{"network":"testnet","code_hash":"{}"}}]}}"#,
                "a".repeat(64),
                "b".repeat(64),
            )
        );
        assert_eq!(logs.content(), "");
    }

    #[tokio::test]
    async fn payment_provider_and_sqlite_details_are_hidden() {
        let secret = "internal-payment-detail";
        let errors = [
            PaymentError::Provider {
                status: 500,
                body: secret.to_owned(),
            },
            PaymentError::Sqlite(rusqlite::Error::InvalidQuery),
        ];

        for error in errors {
            let error = ApiError::from(error);
            assert!(!error.is_payment_retryable());
            let response = error.into_response();
            assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
            let body = response_body(response).await;
            assert_eq!(body, r#"{"error":"internal verifier error"}"#);
            assert!(!body.contains(secret));
        }
    }

    #[tokio::test]
    async fn hidden_git_error_details_are_written_to_application_log() {
        let logs = LogBuffer::default();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .without_time()
            .with_writer(logs.clone())
            .finish();
        let secret = "secret-token";
        let git_error = SourceStorageError::Git {
            command: format!("git push https://user:{secret}@example.com/repository.git main"),
            status: "exit status: 1".to_owned(),
            stderr: "authentication failed".to_owned(),
        };
        let error = RegistryError::VerificationIndex(VerificationIndexError::SourceStorage(
            SourceStorageError::UnpreparedSourceRepository {
                path: PathBuf::from("source-repository"),
                message: git_error.to_string(),
            },
        ));

        let response =
            tracing::subscriber::with_default(subscriber, || ApiError::from(error).into_response());

        let body = response_body(response).await;
        assert!(!body.contains(secret));
        assert!(logs.content().contains(secret));
    }

    #[tokio::test]
    async fn exposed_error_details_are_written_to_application_log() {
        let logs = LogBuffer::default();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .without_time()
            .with_writer(logs.clone())
            .finish();
        let message = "payment_not_found: transaction was not found";

        let response = tracing::subscriber::with_default(subscriber, || {
            ApiError::payment_required(message.to_owned()).into_response()
        });

        assert_eq!(response.status(), StatusCode::PAYMENT_REQUIRED);
        let content = logs.content();
        assert!(content.contains("WARN"), "{content}");
        assert!(content.contains("402 Payment Required"), "{content}");
        assert!(content.contains(message), "{content}");
        assert!(content.contains("verifier operation rejected"), "{content}");
    }

    #[tokio::test]
    async fn untargeted_bad_request_errors_are_not_written_to_application_log() {
        let logs = LogBuffer::default();

        for message in [
            "missing verification target: provide address or code_hash",
            "invalid TON address",
        ] {
            let subscriber = tracing_subscriber::fmt()
                .with_ansi(false)
                .without_time()
                .with_writer(logs.clone())
                .finish();
            let response = tracing::subscriber::with_default(subscriber, || {
                ApiError::bad_request(message.to_owned()).into_response()
            });
            assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        }

        assert_eq!(logs.content(), "");
    }

    #[tokio::test]
    async fn targeted_bad_request_errors_are_written_to_application_log() {
        let logs = LogBuffer::default();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .without_time()
            .with_writer(logs.clone())
            .finish();
        let code_hash = "a".repeat(64);
        let message = "verification-failed\n   > Packaging";

        let response = tracing::subscriber::with_default(subscriber, || {
            ApiError::bad_request(message.to_owned())
                .with_code_hash(&code_hash)
                .into_response()
        });

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let content = logs.content();
        assert!(content.contains("WARN"), "{content}");
        assert!(content.contains("400 Bad Request"), "{content}");
        assert!(
            content.contains(&format!("code_hash={code_hash}")),
            "{content}"
        );
        assert!(content.contains(message), "{content}");
    }

    #[tokio::test]
    async fn not_found_errors_are_not_written_to_application_log() {
        let logs = LogBuffer::default();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .without_time()
            .with_writer(logs.clone())
            .finish();

        let response = tracing::subscriber::with_default(subscriber, || {
            ApiError::not_found("verified source was not found".to_owned()).into_response()
        });

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(logs.content(), "");
    }

    #[tokio::test]
    async fn conflict_errors_are_not_written_to_application_log() {
        let logs = LogBuffer::default();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .without_time()
            .with_writer(logs.clone())
            .finish();

        let response = tracing::subscriber::with_default(subscriber, || {
            ApiError::conflict("payment_used: transaction has already been used".to_owned())
                .into_response()
        });

        assert_eq!(response.status(), StatusCode::CONFLICT);
        assert_eq!(logs.content(), "");
    }
}
