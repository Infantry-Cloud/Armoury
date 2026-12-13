//! The strict check of a cosign Sigstore bundle, on a signature that cosign 3.1.6 wrote (2026-12-12).

use super::*;

const PUBLIC: &str = "-----BEGIN PUBLIC KEY-----
MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEl2yGPXdE9Bt9dFeEp2qTcZMk8IXX
t7YhOo8Proopqk7ebi0dkaWXYDXDY/LNXrR67Y3D+BU0kQLRoc0FdNDGEw==
-----END PUBLIC KEY-----
";
const BLOB: &[u8] = b"{\"a\":1}\n";
const SIGNED: &str = r#"{"mediaType":"application/vnd.dev.sigstore.bundle.v0.3+json","verificationMaterial":{"publicKey":{"hint":"xivdAZXmVJakKFPKHw5BWn6SBNku7/Z6KL/74P9adxA="}},"messageSignature":{"messageDigest":{"algorithm":"SHA2_256","digest":"40ZDICGwQXlRjZYU81YMzXE1Sk7hAd3LiT1pWanWMBw="},"signature":"MEUCIQCEvGoFjL8C678bxO9rEQsBXmwSIfqFvuytaib2sjswzwIgecd08V17M557zAe511698beYnestyYyJtjBGuYEqZRQ="}}"#;

fn checked(signature: &str, blob: &[u8]) -> Result<(), Error> {
    let der = der_of(PUBLIC).unwrap();
    check_strictly(signature.as_bytes(), blob, &der)
}

#[test]
fn the_signature_as_cosign_wrote_it_passes() {
    checked(SIGNED, BLOB).unwrap();
}

#[test]
fn a_byte_that_cosign_does_not_check_is_refused() {
    let other_hint = SIGNED.replace("xivdAZXm", "xivdAZXn");
    let older = SIGNED.replace("v0.3", "v0.2");
    // `Q` and `R` differ only in the two bits past the signature's last byte.
    let non_canonical = SIGNED.replace("EqZRQ=", "EqZRR=");
    let spaced = SIGNED.replace(r#"","verificationMaterial"#, r#"", "verificationMaterial"#);
    let extra = SIGNED.replacen('{', r#"{"x":1,"#, 1);
    let logged = SIGNED.replace(
        r#"="}},"messageSignature"#,
        r#"="},"tlogEntries":[]},"messageSignature"#,
    );
    for (what, signature) in [
        ("another hint", other_hint.as_str()),
        ("an older media type", &older),
        ("non-canonical base64", &non_canonical),
        ("other whitespace", &spaced),
        ("an unknown field", &extra),
        ("a transparency log field", &logged),
    ] {
        assert_ne!(signature, SIGNED, "{what}");
        assert!(
            matches!(checked(signature, BLOB), Err(Error::Malformed(_))),
            "{what}"
        );
    }
    assert!(matches!(
        checked(SIGNED, b"{\"a\":2}\n"),
        Err(Error::Malformed(_))
    ));
}

#[test]
fn the_hint_is_the_sha256_of_the_key_der() {
    let der = der_of(PUBLIC).unwrap();
    assert_eq!(der.len(), 91);
    assert_eq!(
        STANDARD.encode(Sha256::digest(&der)),
        "xivdAZXmVJakKFPKHw5BWn6SBNku7/Z6KL/74P9adxA="
    );
    assert!(der_of("-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----").is_none());
}

#[test]
fn a_spaced_signature_is_written_back_compact() {
    // Go protojson adds a space after some commas, as the darwin-amd64 cosign 3.1.6 does.
    let spaced = SIGNED.replace(",\"", ", \"");
    assert_ne!(spaced, SIGNED);
    assert!(matches!(checked(&spaced, BLOB), Err(Error::Malformed(_))));
    let compact = compacted(spaced.as_bytes(), BLOB).unwrap();
    assert_eq!(std::str::from_utf8(&compact).unwrap(), SIGNED);
    checked(std::str::from_utf8(&compact).unwrap(), BLOB).unwrap();
}

#[test]
fn a_signature_of_another_key_type_is_refused_when_signing() {
    let other_digest = SIGNED.replace("SHA2_256", "SHA2_384");
    let refused = compacted(other_digest.as_bytes(), BLOB);
    assert!(matches!(&refused, Err(Error::Malformed(reason)) if reason.contains("P-256")));
    assert!(compacted(SIGNED.as_bytes(), b"another blob").is_err());
    let older = SIGNED.replace("v0.3", "v0.2");
    assert!(compacted(older.as_bytes(), BLOB).is_err());
}

#[test]
fn a_signature_with_a_field_that_cosign_does_not_write_is_refused_when_signing() {
    let logged = SIGNED.replace(
        r#"="}},"messageSignature"#,
        r#"="},"tlogEntries":[]},"messageSignature"#,
    );
    let extra = SIGNED.replacen('{', r#"{"x":1,"#, 1);
    // An unknown field in each nested object: the public key, the signature and its digest.
    let inside = |at: &str| SIGNED.replacen(at, &format!(r#""x":1,{at}"#), 1);
    for (what, signature) in [
        ("a transparency log field", logged),
        ("an unknown field", extra),
        ("an unknown field of the public key", inside(r#""hint":"#)),
        (
            "an unknown field of the signature",
            inside(r#""messageDigest":"#),
        ),
        ("an unknown field of the digest", inside(r#""algorithm":"#)),
    ] {
        assert_ne!(signature, SIGNED, "{what}");
        let refused = compacted(signature.as_bytes(), BLOB);
        assert!(matches!(refused, Err(Error::Malformed(_))), "{what}");
    }
}
