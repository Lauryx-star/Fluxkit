use super::*;
use std::{io::Write, net::TcpListener, sync::Arc};
use tempfile::tempdir;

fn ignores(policy: CertificatePolicy, url: &str) -> bool {
    policy.ignores(&Url::parse(url).unwrap())
}

#[test]
fn localhost_policy_matches_only_loopback_hosts() {
    use CertificatePolicy::*;
    for url in [
        "https://localhost",
        "https://LOCALHOST:5001/api",
        "https://localhost./",
        "https://api.localhost/",
        "https://127.0.0.1:8443",
        "https://127.8.9.10/",
        "https://[::1]:5001/",
    ] {
        assert!(ignores(IgnoreLocalhost, url), "{url}");
        assert!(ignores(IgnoreAll, url), "{url}");
        assert!(!ignores(Verify, url), "{url}");
    }
    for url in [
        "https://example.test",
        "https://localhost.example.test",
        "https://notlocalhost",
        "https://127.0.0.1.example.test",
        "https://example.test/?host=localhost",
        "https://192.168.0.10",
        "https://[::2]/",
    ] {
        assert!(!ignores(IgnoreLocalhost, url), "{url}");
        assert!(ignores(IgnoreAll, url), "{url}");
    }
}

#[test]
fn policy_is_verified_by_default_and_round_trips() {
    let root = tempdir().unwrap();
    let root = root.path().join("new app data");
    assert_eq!(load(&root).unwrap(), CertificatePolicy::Verify);
    for (policy, name) in [
        (CertificatePolicy::IgnoreAll, "ignoreAll"),
        (CertificatePolicy::IgnoreLocalhost, "ignoreLocalhost"),
        (CertificatePolicy::Verify, "verify"),
    ] {
        save(&root, policy).unwrap();
        assert_eq!(load(&root).unwrap(), policy);
        assert_eq!(serde_json::to_value(policy).unwrap(), name);
    }
}

#[test]
fn unreadable_policy_is_reported_and_falls_back_to_verification() {
    let root = tempdir().unwrap();
    let cache = Mutex::new(None);
    let remote = Url::parse("https://example.test").unwrap();
    for content in [
        "not json",
        r#"{"schemaVersion":2,"certificatePolicy":"ignoreAll"}"#,
        r#"{"schemaVersion":1,"certificatePolicy":"unknown"}"#,
    ] {
        fs::write(root.path().join(FILE), content).unwrap();
        assert!(load(root.path()).is_err());
        let clients = clients(&cache, root.path()).unwrap();
        assert_eq!(clients.policy, CertificatePolicy::Verify);
        assert!(std::ptr::eq(clients.for_url(&remote), &clients.verified));
    }
    save(root.path(), CertificatePolicy::IgnoreAll).unwrap();
    assert_eq!(
        clients(&cache, root.path()).unwrap().policy,
        CertificatePolicy::IgnoreAll
    );
}

/// Serves one HTTPS response per connection. The certificate is untrusted and, because it names
/// another host, also fails hostname verification. Rustls accepts the generated key on every
/// platform, unlike native TLS servers.
fn untrusted_server() -> u16 {
    let key = rcgen::generate_simple_self_signed(vec!["other.example.test".into()]).unwrap();
    let private = rustls::pki_types::PrivatePkcs8KeyDer::from(key.signing_key.serialize_der());
    let config = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_no_client_auth()
    .with_single_cert(vec![key.cert.der().clone()], private.into())
    .unwrap();
    let config = Arc::new(config);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for socket in listener.incoming().flatten() {
            let connection = rustls::ServerConnection::new(config.clone()).unwrap();
            let mut stream = rustls::StreamOwned::new(connection, socket);
            let mut request = Vec::new();
            let mut buffer = [0; 1024];
            while !request.windows(4).any(|end| end == b"\r\n\r\n") {
                match stream.read(&mut buffer) {
                    Ok(count) if count > 0 => request.extend_from_slice(&buffer[..count]),
                    _ => break,
                }
            }
            // A client that rejected the certificate is already gone; serve the next one.
            let _ = stream.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n");
            stream.conn.send_close_notify();
            let _ = stream.flush();
        }
    });
    port
}

#[tokio::test]
async fn untrusted_certificates_are_accepted_only_when_the_policy_allows_it() {
    let port = untrusted_server();
    let root = tempdir().unwrap();
    let cache = Mutex::new(None);
    let url = Url::parse(&format!("https://127.0.0.1:{port}/")).unwrap();
    // Verifying again after a relaxed exchange proves that no relaxed connection is reused.
    for (policy, accepted) in [
        (CertificatePolicy::Verify, false),
        (CertificatePolicy::IgnoreLocalhost, true),
        (CertificatePolicy::Verify, false),
        (CertificatePolicy::IgnoreAll, true),
        (CertificatePolicy::Verify, false),
    ] {
        save(root.path(), policy).unwrap();
        let clients = clients(&cache, root.path()).unwrap();
        let response = clients.for_url(&url).get(url.clone()).send().await;
        assert_eq!(
            response.ok().map(|response| response.status().as_u16()),
            accepted.then_some(204),
            "{policy:?}"
        );
    }
}
