//! `TestCa::issue`: which hosts get a certificate, and what an issued certificate prints.

use gatuno_testkit::{TestCa, TestkitError};

fn refused(authority: &TestCa, host: &str) -> bool {
    matches!(authority.issue(host), Err(TestkitError::HostName(name)) if name == host)
}

#[test]
fn a_dns_name_and_an_ip_address_get_a_certificate() {
    let authority = TestCa::generate().expect("authority");
    for host in [
        "localhost",
        "elsewhere.test",
        "a-b.example",
        "127.0.0.1",
        "::1",
    ] {
        assert!(authority.issue(host).is_ok(), "{host}");
    }
}

#[test]
fn a_host_that_is_neither_is_refused() {
    let authority = TestCa::generate().expect("authority");
    let long_label = "a".repeat(64);
    let hosts = [
        "",
        "[::1]",
        "localhost:443",
        "two words",
        "a..b",
        ".test",
        "-a.test",
        "a-.test",
        "under_score.test",
        "https://localhost",
        "caf\u{e9}.test",
        long_label.as_str(),
    ];
    for host in hosts {
        assert!(refused(&authority, host), "{host:?}");
    }
}

#[test]
fn an_issued_certificate_prints_without_its_key() {
    let authority = TestCa::generate().expect("authority");
    let issued = authority.issue("localhost").expect("issued");
    let printed = format!("{issued:?}");
    assert!(printed.contains("BEGIN CERTIFICATE"), "{printed}");
    assert!(!printed.contains("PRIVATE KEY"), "{printed}");
    assert!(issued.key_pem().contains("PRIVATE KEY"));
}
