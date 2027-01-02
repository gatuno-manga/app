/// Failure while setting up a fixture.
#[derive(Debug, thiserror::Error)]
pub enum TestkitError {
    /// A file or socket operation failed.
    #[error("io error: {0}")]
    IoFailure(#[from] std::io::Error),
    /// Generating a test certificate failed.
    #[error("certificate error: {0}")]
    Certificate(#[from] rcgen::Error),
    /// A certificate was asked for a host that is neither an IP address nor a DNS name.
    #[error("not an IP address or a DNS name: {0:?}")]
    HostName(String),
    /// The TLS configuration of a listener was refused.
    #[error("tls error: {0}")]
    Tls(#[from] tokio_rustls::rustls::Error),
    /// The check of client certificates of a listener could not be set up.
    #[error("client verifier error: {0}")]
    ClientVerifier(#[from] tokio_rustls::rustls::server::VerifierBuilderError),
    /// The broker did not accept connections in time or stopped early.
    #[error("broker did not become ready after {0} attempts")]
    BrokerNotReady(usize),
    /// `architecture.toml` could not be read.
    #[error("architecture table error: {0}")]
    Table(#[from] gatuno_architecture::CheckError),
    /// No recorded answer has this name, or the answer has no such field.
    #[error("the api was not recorded to answer {0:?}")]
    NotRecorded(String),
    /// The test session could not be set up.
    #[error("test session error")]
    Session,
    /// A benchmark's set-up or measured operation failed, so its timings are not a result.
    #[error("{failures} benchmark operations failed, the first with: {first}")]
    BenchFailed {
        /// How many results were failures.
        failures: usize,
        /// The first failure, as its `Debug` text.
        first: String,
    },
}
