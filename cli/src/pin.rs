use crate::ca;
use rustls::{
    ClientConfig, RootCertStore,
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime},
};
use sha2::{Digest, Sha256};
use std::error::Error;
use std::fmt;
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug)]
struct PinVerifier {
    inner: Arc<rustls::client::WebPkiServerVerifier>,
    expected: Option<String>,
    leaf: Mutex<Option<Vec<u8>>>,
}

impl PinVerifier {
    fn new(roots: RootCertStore, expected: Option<String>) -> Result<Self, Box<dyn Error>> {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let inner = rustls::client::WebPkiServerVerifier::builder_with_provider(
            Arc::new(roots),
            provider,
        )
        .build()?;
        Ok(Self {
            inner,
            expected,
            leaf: Mutex::new(None),
        })
    }

    fn take_leaf(&self) -> Option<Vec<u8>> {
        self.leaf.lock().unwrap().take()
    }
}

impl ServerCertVerifier for PinVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let result = self.inner.verify_server_cert(
            end_entity,
            intermediates,
            server_name,
            ocsp_response,
            now,
        )?;
        if let Some(expected) = &self.expected {
            if !expected.eq_ignore_ascii_case(&format_fingerprint(end_entity.as_ref())) {
                return Err(rustls::Error::InvalidCertificate(
                    rustls::CertificateError::ApplicationVerificationFailure,
                ));
            }
        } else {
            *self.leaf.lock().unwrap() = Some(end_entity.as_ref().to_vec());
        }
        Ok(result)
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.inner.supported_verify_schemes()
    }
}

pub fn fetch_fingerprint(url: &str) -> Result<String, Box<dyn Error>> {
    let ca_pem = ca::ca_root_pem()?;
    let client_cert = load_client_cert()?;
    fetch_fingerprint_with_certs(url, &ca_pem, client_cert, crate::get_default_timeout())
}

pub(crate) struct PinnedClients {
    ca_pem: String,
    client_cert: (Vec<CertificateDer<'static>>, PrivateKeyDer<'static>),
    timeout: std::time::Duration,
    attempted: AtomicBool,
    ready: AtomicBool,
}

impl PinnedClients {
    #[cfg(test)]
    pub(crate) fn for_test(
        ca_pem: String,
        client_cert: (Vec<CertificateDer<'static>>, PrivateKeyDer<'static>),
        timeout: std::time::Duration,
    ) -> Self {
        Self {
            ca_pem,
            client_cert,
            timeout,
            attempted: AtomicBool::new(false),
            ready: AtomicBool::new(false),
        }
    }

    pub(crate) fn load() -> Result<Self, Box<dyn Error>> {
        let client_cert = load_client_cert().map_err(|err| {
            format!(
                "cannot load client credentials — run `brewmble cert issue --kind client`: {err}"
            )
        })?;
        Ok(Self {
            ca_pem: ca::ca_root_pem()?,
            client_cert,
            timeout: crate::get_default_timeout(),
            attempted: AtomicBool::new(false),
            ready: AtomicBool::new(false),
        })
    }

    pub(crate) fn connect(
        &self,
        node: &crate::NodeConfig,
    ) -> Result<(reqwest::blocking::Client, PinOutcome), Box<dyn Error>> {
        self.attempted.store(true, Ordering::Relaxed);
        let connection = connect_with(
            node,
            |url| {
                fetch_fingerprint_with_certs(
                    url,
                    &self.ca_pem,
                    self.clone_client_cert(),
                    self.timeout,
                )
            },
            |expected| {
                build_client(
                    &self.ca_pem,
                    self.clone_client_cert(),
                    expected,
                    self.timeout,
                )
            },
        )?;
        self.ready.store(true, Ordering::Relaxed);
        Ok(connection)
    }

    fn clone_client_cert(&self) -> (Vec<CertificateDer<'static>>, PrivateKeyDer<'static>) {
        (self.client_cert.0.clone(), self.client_cert.1.clone_key())
    }

    pub(crate) fn finish(&self) -> Result<(), Box<dyn Error>> {
        if self.attempted.load(Ordering::Relaxed) && !self.ready.load(Ordering::Relaxed) {
            return Err("no targets passed certificate pin verification".into());
        }
        Ok(())
    }
}

fn connect_with(
    node: &crate::NodeConfig,
    fetch: impl FnOnce(&str) -> Result<String, Box<dyn Error>>,
    build: impl FnOnce(String) -> Result<reqwest::blocking::Client, Box<dyn Error>>,
) -> Result<(reqwest::blocking::Client, PinOutcome), Box<dyn Error>> {
    let outcome = check_pin_with_fetcher(node, &node.address, fetch)?;
    let expected = match &outcome {
        PinOutcome::Learned(fp) => fp,
        PinOutcome::Matched => node.fingerprint.as_ref().unwrap(),
    };
    Ok((build(expected.clone())?, outcome))
}

fn build_client(
    ca_pem: &str,
    client_cert: (Vec<CertificateDer<'static>>, PrivateKeyDer<'static>),
    expected: String,
    timeout: std::time::Duration,
) -> Result<reqwest::blocking::Client, Box<dyn Error>> {
    let verifier = Arc::new(PinVerifier::new(root_store(ca_pem)?, Some(expected))?);
    Ok(reqwest::blocking::Client::builder()
        .tls_backend_preconfigured(tls_config(verifier, client_cert)?)
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(timeout)
        .build()?)
}

fn fetch_fingerprint_with_certs(
    url: &str,
    ca_pem: &str,
    client_cert: (Vec<CertificateDer<'static>>, PrivateKeyDer<'static>),
    timeout: std::time::Duration,
) -> Result<String, Box<dyn Error>> {
    let (server_name, addrs) = resolve_url_addresses(url)?;
    fetch_fingerprint_with_addrs(server_name, addrs, ca_pem, client_cert, timeout)
}

fn resolve_url_addresses(
    url: &str,
) -> Result<(ServerName<'static>, Vec<std::net::SocketAddr>), Box<dyn Error>> {
    let (host, port) = parse_host_port(url)?;
    // IPv6 URLs use brackets; strip them for DNS/IP resolution and SNI.
    let resolution_host = host.trim_start_matches('[').trim_end_matches(']');
    let server_name = ServerName::try_from(resolution_host.to_string())?;
    let addrs: Vec<std::net::SocketAddr> = (resolution_host, port).to_socket_addrs()?.collect();
    if addrs.is_empty() {
        return Err(format!("could not resolve {}:{}", host, port).into());
    }
    Ok((server_name, addrs))
}

fn fetch_fingerprint_with_addrs(
    server_name: ServerName<'static>,
    addrs: Vec<std::net::SocketAddr>,
    ca_pem: &str,
    client_cert: (Vec<CertificateDer<'static>>, PrivateKeyDer<'static>),
    timeout: std::time::Duration,
) -> Result<String, Box<dyn Error>> {
    let roots = root_store(ca_pem)?;
    let mut last_err: Option<Box<dyn Error>> = None;
    for addr in addrs {
        let verifier = Arc::new(PinVerifier::new(roots.clone(), None)?);
        let config = Arc::new(tls_config(
            verifier.clone(),
            (client_cert.0.clone(), client_cert.1.clone_key()),
        )?);
        match try_fetch_at_address(addr, server_name.clone(), config, verifier, timeout) {
            Ok(fp) => return Ok(fp),
            Err(e) => last_err = Some(e),
        }
    }

    Err(last_err.unwrap_or_else(|| "all addresses failed".into()))
}

fn root_store(ca_pem: &str) -> Result<RootCertStore, Box<dyn Error>> {
    let mut ca_reader = std::io::BufReader::new(ca_pem.as_bytes());
    let mut roots = RootCertStore::empty();
    for cert in rustls_pemfile::certs(&mut ca_reader) {
        roots.add(cert?)?;
    }
    Ok(roots)
}

fn tls_config(
    verifier: Arc<PinVerifier>,
    client_cert: (Vec<CertificateDer<'static>>, PrivateKeyDer<'static>),
) -> Result<ClientConfig, rustls::Error> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_client_auth_cert(client_cert.0, client_cert.1)
}

fn try_fetch_at_address(
    addr: std::net::SocketAddr,
    server_name: ServerName<'static>,
    config: Arc<ClientConfig>,
    verifier: Arc<PinVerifier>,
    timeout: std::time::Duration,
) -> Result<String, Box<dyn Error>> {
    let sock = TcpStream::connect_timeout(&addr, timeout)?;
    let mut stream = sock.try_clone()?;

    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut conn = match rustls::ClientConnection::new(config, server_name) {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(Err(format!("tls init: {e}")));
                return;
            }
        };
        let result = conn.complete_io(&mut stream).map(|_| ());
        let _ = tx.send(result.map_err(|e| format!("tls handshake: {e}")));
    });

    match rx.recv_timeout(timeout) {
        Ok(Ok(())) => {}
        Ok(Err(e)) => return Err(e.into()),
        Err(_) => {
            let _ = sock.shutdown(Shutdown::Both);
            return Err(format!("pin check timed out after {:?}", timeout).into());
        }
    }

    let leaf = verifier.take_leaf().ok_or("no leaf certificate captured")?;
    Ok(format_fingerprint(&leaf))
}

fn load_client_cert()
-> Result<(Vec<CertificateDer<'static>>, PrivateKeyDer<'static>), Box<dyn Error>> {
    let cert_pem = ca::client_cert_pem()?;
    let key_pem = ca::client_key_pem()?;

    let mut cert_reader = std::io::BufReader::new(cert_pem.as_bytes());
    let certs: Vec<CertificateDer<'static>> =
        rustls_pemfile::certs(&mut cert_reader).collect::<Result<Vec<_>, _>>()?;

    let mut key_reader = std::io::BufReader::new(key_pem.as_bytes());
    let key = rustls_pemfile::private_key(&mut key_reader)?
        .ok_or("no client private key found in keyring")?;

    Ok((certs, key))
}

fn parse_host_port(url: &str) -> Result<(String, u16), Box<dyn Error>> {
    let rest = url
        .strip_prefix("https://")
        .ok_or("url must use https scheme")?;

    if let Some(inner) = rest.strip_prefix('[') {
        let (host, port_str) = inner
            .split_once("]:")
            .map(|(h, p)| (format!("[{}]", h), p))
            .or_else(|| inner.strip_suffix(']').map(|h| (format!("[{}]", h), "443")))
            .ok_or("invalid IPv6 URL")?;
        let port = port_str.parse()?;
        return Ok((host, port));
    }

    let (host, port_str) = rest.split_once(':').unwrap_or((rest, "443"));
    let port = port_str.parse()?;
    Ok((host.to_string(), port))
}

fn format_fingerprint(der: &[u8]) -> String {
    let hash = Sha256::digest(der);
    hash.iter()
        .map(|b| format!("{:02x}", b))
        .collect::<Vec<_>>()
        .join(":")
}

#[derive(Debug)]
pub enum PinOutcome {
    Learned(String),
    Matched,
}

pub fn check_pin(node: &crate::NodeConfig, address: &str) -> Result<PinOutcome, Box<dyn Error>> {
    check_pin_with_fetcher(node, address, fetch_fingerprint)
}

fn check_pin_with_fetcher(
    node: &crate::NodeConfig,
    address: &str,
    fetch: impl FnOnce(&str) -> Result<String, Box<dyn Error>>,
) -> Result<PinOutcome, Box<dyn Error>> {
    let url = crate::resolve_url(address);
    let observed = fetch(&url)?;

    match &node.fingerprint {
        None => Ok(PinOutcome::Learned(observed)),
        Some(expected) => {
            if expected.eq_ignore_ascii_case(&observed) {
                Ok(PinOutcome::Matched)
            } else {
                Err(format!(
                    "fingerprint mismatch for {}: expected {}, got {}; run 'brewmble node --repin {}' to accept the new identity",
                    node_name(node),
                    expected,
                    observed,
                    node_name(node),
                )
                .into())
            }
        }
    }
}

pub(crate) fn node_name(node: &crate::NodeConfig) -> &str {
    node.name.as_deref().unwrap_or(&node.address)
}

impl fmt::Display for PinOutcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PinOutcome::Learned(fp) => write!(f, "learned fingerprint {}", fp),
            PinOutcome::Matched => write!(f, "fingerprint matched"),
        }
    }
}

#[cfg(test)]
pub(crate) fn test_certs() -> (String, String, String, String, String) {
    use rcgen::{
        BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, KeyPair,
        PKCS_ECDSA_P256_SHA256, SanType,
    };
    let ca_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
    let mut ca_params = CertificateParams::new(Vec::<String>::new()).unwrap();
    ca_params
        .distinguished_name
        .push(DnType::CommonName, "test-ca");
    ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let ca_cert = ca_params.self_signed(&ca_key).unwrap();

    let issuer = rcgen::Issuer::new(
        {
            let mut p = CertificateParams::new(Vec::<String>::new()).unwrap();
            p.distinguished_name.push(DnType::CommonName, "test-ca");
            p.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
            p
        },
        ca_key,
    );

    let server_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
    let mut server_params = CertificateParams::new(Vec::<String>::new()).unwrap();
    server_params
        .distinguished_name
        .push(DnType::CommonName, "test-server");
    server_params.subject_alt_names = vec![SanType::IpAddress(std::net::IpAddr::V4(
        std::net::Ipv4Addr::LOCALHOST,
    ))];
    server_params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    let server_cert = server_params.signed_by(&server_key, &issuer).unwrap();

    let client_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
    let mut client_params = CertificateParams::new(Vec::<String>::new()).unwrap();
    client_params
        .distinguished_name
        .push(DnType::CommonName, "test-client");
    client_params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ClientAuth];
    let client_cert = client_params.signed_by(&client_key, &issuer).unwrap();

    (
        ca_cert.pem(),
        server_cert.pem(),
        server_key.serialize_pem(),
        client_cert.pem(),
        client_key.serialize_pem(),
    )
}

#[cfg(test)]
pub(crate) fn run_tls_server(
    ca_pem: &str,
    server_cert_pem: &str,
    server_key_pem: &str,
) -> (std::net::SocketAddr, std::thread::JoinHandle<usize>) {
    use std::io::{Read, Write};

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();

    let mut cert_reader = std::io::BufReader::new(server_cert_pem.as_bytes());
    let certs: Vec<CertificateDer<'static>> = rustls_pemfile::certs(&mut cert_reader)
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    let mut key_reader = std::io::BufReader::new(server_key_pem.as_bytes());
    let key = rustls_pemfile::private_key(&mut key_reader)
        .unwrap()
        .unwrap();

    let mut roots = RootCertStore::empty();
    let mut ca_reader = std::io::BufReader::new(ca_pem.as_bytes());
    for cert in rustls_pemfile::certs(&mut ca_reader) {
        roots.add(cert.unwrap()).unwrap();
    }

    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_client_cert_verifier(
            rustls::server::WebPkiClientVerifier::builder_with_provider(Arc::new(roots), provider)
                .build()
                .unwrap(),
        )
        .with_single_cert(certs, key)
        .unwrap();
    let config = Arc::new(config);

    let worker = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        let mut conn = rustls::ServerConnection::new(config).unwrap();
        let mut tls = rustls::Stream::new(&mut conn, &mut stream);
        let mut buf = [0u8; 1024];
        let bytes = tls.read(&mut buf).unwrap_or(0);
        if bytes > 0 {
            tls.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
                .unwrap();
            tls.flush().unwrap();
        }
        bytes
    });

    (addr, worker)
}

#[cfg(test)]
const DEFAULT_TLS_RESPONSE: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok";

#[cfg(test)]
pub(crate) fn run_tls_server_with_count(
    ca_pem: &str,
    server_cert_pem: &str,
    server_key_pem: &str,
    count: usize,
) -> (std::net::SocketAddr, std::thread::JoinHandle<Vec<usize>>) {
    run_tls_server_with_count_and_delay(
        ca_pem,
        server_cert_pem,
        server_key_pem,
        count,
        std::time::Duration::ZERO,
        DEFAULT_TLS_RESPONSE,
    )
}

#[cfg(test)]
pub(crate) fn run_tls_server_with_count_and_delay(
    ca_pem: &str,
    server_cert_pem: &str,
    server_key_pem: &str,
    count: usize,
    delay: std::time::Duration,
    response: &[u8],
) -> (std::net::SocketAddr, std::thread::JoinHandle<Vec<usize>>) {
    use std::io::{Read, Write};

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let response = response.to_vec();

    let mut cert_reader = std::io::BufReader::new(server_cert_pem.as_bytes());
    let certs: Vec<CertificateDer<'static>> = rustls_pemfile::certs(&mut cert_reader)
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    let mut key_reader = std::io::BufReader::new(server_key_pem.as_bytes());
    let key = rustls_pemfile::private_key(&mut key_reader)
        .unwrap()
        .unwrap();

    let mut roots = RootCertStore::empty();
    let mut ca_reader = std::io::BufReader::new(ca_pem.as_bytes());
    for cert in rustls_pemfile::certs(&mut ca_reader) {
        roots.add(cert.unwrap()).unwrap();
    }

    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_client_cert_verifier(
            rustls::server::WebPkiClientVerifier::builder_with_provider(Arc::new(roots), provider)
                .build()
                .unwrap(),
        )
        .with_single_cert(certs, key)
        .unwrap();
    let config = Arc::new(config);

    let worker = std::thread::spawn(move || {
        let mut bytes_read = Vec::with_capacity(count);
        for _ in 0..count {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                .unwrap();
            if !delay.is_zero() {
                std::thread::sleep(delay);
            }
            let mut conn = rustls::ServerConnection::new(config.clone()).unwrap();
            let mut tls = rustls::Stream::new(&mut conn, &mut stream);
            let mut buf = [0u8; 1024];
            let bytes = tls.read(&mut buf).unwrap_or(0);
            if bytes > 0 {
                if !delay.is_zero() {
                    std::thread::sleep(delay);
                }
                tls.write_all(&response).unwrap();
                tls.flush().unwrap();
            }
            bytes_read.push(bytes);
        }
        bytes_read
    });

    (addr, worker)
}

#[cfg(test)]
pub(crate) fn run_tls_request_recorder(
    ca_pem: &str,
    server_cert_pem: &str,
    server_key_pem: &str,
    count: usize,
) -> (std::net::SocketAddr, std::thread::JoinHandle<Vec<String>>) {
    use std::io::{Read, Write};

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();

    let mut cert_reader = std::io::BufReader::new(server_cert_pem.as_bytes());
    let certs: Vec<CertificateDer<'static>> = rustls_pemfile::certs(&mut cert_reader)
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    let mut key_reader = std::io::BufReader::new(server_key_pem.as_bytes());
    let key = rustls_pemfile::private_key(&mut key_reader)
        .unwrap()
        .unwrap();

    let mut roots = RootCertStore::empty();
    let mut ca_reader = std::io::BufReader::new(ca_pem.as_bytes());
    for cert in rustls_pemfile::certs(&mut ca_reader) {
        roots.add(cert.unwrap()).unwrap();
    }

    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_client_cert_verifier(
            rustls::server::WebPkiClientVerifier::builder_with_provider(Arc::new(roots), provider)
                .build()
                .unwrap(),
        )
        .with_single_cert(certs, key)
        .unwrap();
    let config = Arc::new(config);

    let response_body = br#"{"message":"ok","updates":[]}"#;
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}",
        response_body.len(),
        String::from_utf8_lossy(response_body)
    );

    let worker = std::thread::spawn(move || {
        let mut bodies = Vec::with_capacity(count);
        for _ in 0..count {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                .unwrap();
            let mut conn = rustls::ServerConnection::new(config.clone()).unwrap();
            let mut tls = rustls::Stream::new(&mut conn, &mut stream);
            let mut buf = [0u8; 4096];
            let bytes = tls.read(&mut buf).unwrap_or(0);
            if bytes > 0 {
                let request = String::from_utf8_lossy(&buf[..bytes]);
                let body = request.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
                tls.write_all(response.as_bytes()).unwrap();
                tls.flush().unwrap();
                bodies.push(body);
            } else {
                bodies.push(String::new());
            }
        }
        bodies
    });

    (addr, worker)
}

#[cfg(test)]
pub(crate) fn load_client_cert_from_pem(
    cert_pem: &str,
    key_pem: &str,
) -> (Vec<CertificateDer<'static>>, PrivateKeyDer<'static>) {
    let mut cert_reader = std::io::BufReader::new(cert_pem.as_bytes());
    let certs: Vec<CertificateDer<'static>> = rustls_pemfile::certs(&mut cert_reader)
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    let mut key_reader = std::io::BufReader::new(key_pem.as_bytes());
    let key = rustls_pemfile::private_key(&mut key_reader)
        .unwrap()
        .unwrap();
    (certs, key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_host_port_ipv4_with_port() {
        assert_eq!(
            parse_host_port("https://1.2.3.4:8080").unwrap(),
            ("1.2.3.4".to_string(), 8080)
        );
    }

    #[test]
    fn test_parse_host_port_ipv4_default() {
        assert_eq!(
            parse_host_port("https://1.2.3.4").unwrap(),
            ("1.2.3.4".to_string(), 443)
        );
    }

    #[test]
    fn test_parse_host_port_ipv6_with_port() {
        assert_eq!(
            parse_host_port("https://[::1]:8080").unwrap(),
            ("[::1]".to_string(), 8080)
        );
    }

    #[test]
    fn test_parse_host_port_ipv6_default() {
        assert_eq!(
            parse_host_port("https://[::1]").unwrap(),
            ("[::1]".to_string(), 443)
        );
    }

    #[test]
    fn test_format_fingerprint() {
        let fp = format_fingerprint(b"hello");
        assert_eq!(fp.len(), 95); // 32 bytes -> 64 hex chars + 31 colons
        assert!(fp.contains(':'));
    }

    #[test]
    fn test_check_pin_learns() {
        let node = crate::NodeConfig {
            name: Some("node1".to_string()),
            address: "1.2.3.4:4712".to_string(),
            fingerprint: None,
        };
        let outcome =
            check_pin_with_fetcher(&node, &node.address, |_| Ok("aa:bb".to_string())).unwrap();
        assert!(matches!(outcome, PinOutcome::Learned(fp) if fp == "aa:bb"));
    }

    #[test]
    fn test_check_pin_matches() {
        let node = crate::NodeConfig {
            name: Some("node1".to_string()),
            address: "1.2.3.4:4712".to_string(),
            fingerprint: Some("AA:BB".to_string()),
        };
        let outcome =
            check_pin_with_fetcher(&node, &node.address, |_| Ok("aa:bb".to_string())).unwrap();
        assert!(matches!(outcome, PinOutcome::Matched));
    }

    #[test]
    fn test_check_pin_mismatch_message() {
        let node = crate::NodeConfig {
            name: Some("node1".to_string()),
            address: "1.2.3.4:4712".to_string(),
            fingerprint: Some("aa:bb".to_string()),
        };
        let err =
            check_pin_with_fetcher(&node, &node.address, |_| Ok("cc:dd".to_string())).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("fingerprint mismatch for node1"));
        assert!(msg.contains("expected aa:bb"));
        assert!(msg.contains("got cc:dd"));
        assert!(msg.contains("brewmble node --repin node1"));
    }

    #[test]
    fn test_failed_probe_sends_no_http_request() {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let (ca_pem, server_cert, server_key, client_cert, client_key) = test_certs();
        let (addr, server) = run_tls_server(&ca_pem, &server_cert, &server_key);
        let node = crate::NodeConfig {
            name: None,
            address: addr.to_string(),
            fingerprint: Some(format_fingerprint(b"different certificate")),
        };
        let result = connect_with(
            &node,
            |url| {
                fetch_fingerprint_with_certs(
                    url,
                    &ca_pem,
                    load_client_cert_from_pem(&client_cert, &client_key),
                    std::time::Duration::from_secs(5),
                )
            },
            |_| panic!("must not create a request client after a failed probe"),
        );
        assert!(matches!(result, Err(err) if err.to_string().contains("fingerprint mismatch")));
        assert_eq!(server.join().unwrap(), 0);
    }

    #[test]
    fn test_http_connection_enforces_pin() {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let (ca_pem, server_cert, server_key, client_cert, client_key) = test_certs();
        for (fingerprint, matches) in [
            (format_fingerprint(b"different certificate"), false),
            (ca::fingerprint(&server_cert).unwrap().to_uppercase(), true),
        ] {
            let (addr, server) = run_tls_server(&ca_pem, &server_cert, &server_key);
            let client = build_client(
                &ca_pem,
                load_client_cert_from_pem(&client_cert, &client_key),
                fingerprint,
                std::time::Duration::from_secs(5),
            )
            .unwrap();
            let response = client.get(format!("https://{addr}/status")).send();
            assert_eq!(response.is_ok(), matches);
            assert_eq!(server.join().unwrap() > 0, matches);
        }
    }

    #[test]
    fn test_client_batch_fails_only_when_every_target_is_skipped() {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let (ca_pem, server_cert, server_key, client_cert, client_key) = test_certs();
        let clients = PinnedClients {
            ca_pem,
            client_cert: load_client_cert_from_pem(&client_cert, &client_key),
            timeout: std::time::Duration::from_secs(5),
            attempted: AtomicBool::new(false),
            ready: AtomicBool::new(false),
        };
        assert!(clients.finish().is_ok());

        let mut node = crate::NodeConfig {
            name: None,
            address: "http://127.0.0.1".to_string(),
            fingerprint: None,
        };
        assert!(clients.connect(&node).is_err());
        assert!(matches!(
            clients.finish(),
            Err(err) if err.to_string() == "no targets passed certificate pin verification"
        ));

        let (addr, server) = run_tls_server(&clients.ca_pem, &server_cert, &server_key);
        node.address = addr.to_string();
        assert!(clients.connect(&node).is_ok());
        assert_eq!(server.join().unwrap(), 0);
        assert!(clients.finish().is_ok());
    }

    #[test]
    fn test_fetch_fingerprint_times_out_on_stalled_handshake() {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            for s in listener.incoming().flatten() {
                // Accept the connection but never send any data back.
                std::thread::sleep(std::time::Duration::from_secs(30));
                let _ = s.shutdown(std::net::Shutdown::Both);
            }
        });

        let (ca_pem, _, _, client_cert_pem, client_key_pem) = test_certs();
        let (certs, key) = load_client_cert_from_pem(&client_cert_pem, &client_key_pem);

        let timeout = std::time::Duration::from_secs(1);
        let start = std::time::Instant::now();
        let result = fetch_fingerprint_with_certs(
            &format!("https://127.0.0.1:{}", port),
            &ca_pem,
            (certs, key),
            timeout,
        );
        let elapsed = start.elapsed();

        drop(handle);

        assert!(result.is_err(), "expected error from stalled handshake");
        assert!(
            elapsed < std::time::Duration::from_secs(10),
            "timed out but took too long: {:?}",
            elapsed
        );
    }

    #[test]
    fn test_resolve_url_addresses_ipv4() {
        let (server_name, addrs) = resolve_url_addresses("https://127.0.0.1:4712").unwrap();
        assert_eq!(addrs.len(), 1);
        assert!(addrs[0].is_ipv4());
        assert!(matches!(server_name, ServerName::IpAddress(_)));
    }

    #[test]
    fn test_resolve_url_addresses_ipv6() {
        let (server_name, addrs) = resolve_url_addresses("https://[::1]:4712").unwrap();
        assert_eq!(addrs.len(), 1);
        assert!(addrs[0].is_ipv6());
        assert!(matches!(server_name, ServerName::IpAddress(_)));
    }

    #[test]
    fn test_fetch_fingerprint_fallback_to_second_address() {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

        let (ca_pem, server_cert_pem, server_key_pem, client_cert_pem, client_key_pem) =
            test_certs();
        let (server_addr, server) = run_tls_server(&ca_pem, &server_cert_pem, &server_key_pem);
        let port = server_addr.port();
        let (certs, key) = load_client_cert_from_pem(&client_cert_pem, &client_key_pem);

        let server_name = ServerName::try_from("127.0.0.1".to_string()).unwrap();
        let addrs = vec![
            std::net::SocketAddr::new(std::net::IpAddr::V6(std::net::Ipv6Addr::LOCALHOST), port),
            std::net::SocketAddr::new(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST), port),
        ];

        let result = fetch_fingerprint_with_addrs(
            server_name,
            addrs,
            &ca_pem,
            (certs, key),
            std::time::Duration::from_secs(5),
        );
        assert!(
            result.is_ok(),
            "expected fallback to IPv4 to succeed: {:?}",
            result.err()
        );
        assert_eq!(result.unwrap().len(), 95);
        assert_eq!(server.join().unwrap(), 0);
    }

    #[test]
    fn test_fetch_fingerprint_fails_when_all_addresses_fail() {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

        let (ca_pem, _, _, client_cert_pem, client_key_pem) = test_certs();
        let (certs, key) = load_client_cert_from_pem(&client_cert_pem, &client_key_pem);

        let server_name = ServerName::try_from("127.0.0.1".to_string()).unwrap();
        let addrs = vec![std::net::SocketAddr::new(
            std::net::IpAddr::V4(std::net::Ipv4Addr::new(127, 0, 0, 1)),
            1,
        )];

        let result = fetch_fingerprint_with_addrs(
            server_name,
            addrs,
            &ca_pem,
            (certs, key),
            std::time::Duration::from_secs(1),
        );
        assert!(result.is_err());
    }
}
