//! Integration tests against a live EPP mock server
//!
//! These tests run only when `EPP_MOCK_ADDR` is set (for example `127.0.0.1:7700`) and
//! otherwise pass without doing anything. They expect the `riftcell/epp-mock` image
//! (<https://github.com/riftcell/epp-test>) started with `tests/resources/epp-mock/seed.yaml`:
//!
//! ```sh
//! docker run --rm -p 7700:7700 -v ./tests/resources/epp-mock/seed.yaml:/seed.yaml:ro \
//!     -e EPP_MOCK_SEED=/seed.yaml riftcell/epp-mock:latest
//! EPP_MOCK_ADDR=127.0.0.1:7700 cargo test --test epp_mock
//! ```
//!
//! The mock uses a self-signed certificate that changes on every start, so the
//! client skips certificate verification here. Never do that against a real registry.

#![cfg(feature = "__rustls")]

use std::sync::Arc;
use std::time::Duration;

use instant_epp::client::RustlsConnector;
use instant_epp::login::Login;
use instant_epp::logout::Logout;
use instant_epp::poll::{Ack, Poll, PollData};
use instant_epp::response::ResultCode;
use instant_epp::EppClient;
use tokio_rustls::rustls::client::danger::{
    HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier,
};
use tokio_rustls::rustls::crypto::{
    verify_tls12_signature, verify_tls13_signature, CryptoProvider,
};
use tokio_rustls::rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use tokio_rustls::rustls::{ClientConfig, DigitallySignedStruct, SignatureScheme};

/// Login ID that owns the seeded poll messages
const REGISTRAR: &str = "reg-a";

fn mock_server() -> Option<(String, u16)> {
    let addr = std::env::var("EPP_MOCK_ADDR").ok()?;
    let (host, port) = addr
        .rsplit_once(':')
        .expect("EPP_MOCK_ADDR must be host:port");
    Some((host.to_owned(), port.parse().expect("invalid port")))
}

async fn connect(server: (String, u16)) -> EppClient<RustlsConnector> {
    let provider = CryptoProvider::get_default()
        .cloned()
        .unwrap_or_else(|| Arc::new(default_provider()));
    let config = ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .unwrap()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(AcceptAnyCert(provider)))
        .with_no_client_auth();

    let connector = RustlsConnector::builder(server)
        .unwrap()
        .build_with_config(Arc::new(config));
    let mut client = EppClient::new(connector, "epp-mock".into(), Duration::from_secs(10))
        .await
        .unwrap();

    let login = Login::new(REGISTRAR, "password", None, None);
    let rsp = client.transact(&login, "login").await.unwrap();
    assert_eq!(rsp.result.code, ResultCode::CommandCompletedSuccessfully);
    client
}

#[tokio::test]
async fn poll_domain_pending_action() {
    let Some(server) = mock_server() else {
        eprintln!("EPP_MOCK_ADDR is not set, skipping");
        return;
    };
    let mut client = connect(server).await;

    // The seed queues an approved and a denied pending action, in that order.
    let expected = [("approved.example", true), ("denied.example", false)];
    for (i, (name, result)) in expected.into_iter().enumerate() {
        let rsp = client.transact(&Poll, &format!("poll-{i}")).await.unwrap();
        assert_eq!(
            rsp.result.code,
            ResultCode::CommandCompletedSuccessfullyAckToDequeue
        );
        let Some(PollData::DomainPendingAction(pan)) = rsp.res_data() else {
            panic!("expected domain:panData, got {:?}", rsp.res_data());
        };
        assert_eq!(pan.name.name, name);
        assert_eq!(pan.name.result, result);
        assert!(!pan.tr_ids.server_tr_id.is_empty());
        assert_eq!(pan.date.to_string(), "2026-01-15T10:00:00Z");

        let id = rsp.message_queue().unwrap().id.clone();
        let ack = Ack { message_id: &id };
        let rsp = client.transact(&ack, &format!("ack-{i}")).await.unwrap();
        assert_eq!(rsp.result.code, ResultCode::CommandCompletedSuccessfully);
    }

    let rsp = client.transact(&Logout, "logout").await.unwrap();
    assert_eq!(
        rsp.result.code,
        ResultCode::CommandCompletedSuccessfullyEndingSession
    );
}

#[cfg(feature = "rustls-aws-lc-rs")]
fn default_provider() -> CryptoProvider {
    tokio_rustls::rustls::crypto::aws_lc_rs::default_provider()
}

#[cfg(all(feature = "rustls-ring", not(feature = "rustls-aws-lc-rs")))]
fn default_provider() -> CryptoProvider {
    tokio_rustls::rustls::crypto::ring::default_provider()
}

/// Accepts any server certificate, for the mock's self-signed one
#[derive(Debug)]
struct AcceptAnyCert(Arc<CryptoProvider>);

impl ServerCertVerifier for AcceptAnyCert {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, tokio_rustls::rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, tokio_rustls::rustls::Error> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, tokio_rustls::rustls::Error> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}
