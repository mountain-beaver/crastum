//! Sealing, opening and the header of the vault (docs/sync.md, "Encryption").

use atlas_sync::crypto::{
    HEADER_NAME, SealError, VaultHeader, VaultKey, check_key, create_vault, create_vault_with_kdf,
    open, open_vault, seal,
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use chacha20poly1305::ChaCha20Poly1305;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use hkdf::Hkdf;
use sha2::Sha256;

/// The cheapest costs a header may ask for: debug builds derive slowly.
const M: u32 = 19 * 1024;
const T: u32 = 2;

const VAULT: &str = "vault-1";
const NAME: &str = "ops/d/1700000000000-0000000001.bin.enc";

fn key(byte: u8) -> VaultKey {
    VaultKey::from_base64(&STANDARD.encode([byte; 32])).unwrap()
}

#[test]
fn a_new_vault_uses_full_costs_and_survives_the_bucket() {
    let (header, key) = create_vault("correct horse battery staple").unwrap();
    assert_eq!(
        (header.kdf.m_kib, header.kdf.t, header.kdf.p),
        (64 * 1024, 3, 4)
    );
    assert_eq!(header.kdf.alg, "argon2id");
    assert_eq!(header.kdf.salt.len(), 16);
    let read = VaultHeader::parse(&header.to_bytes()).unwrap();
    assert_eq!(read, header);
    check_key(&read, &key).unwrap();
    let json: serde_json::Value = serde_json::from_slice(&header.to_bytes()).unwrap();
    assert_eq!(json["format"], "crastum-sync");
    assert_eq!(json["version"], 1);
    assert_eq!(
        json["kdf"]["salt"],
        STANDARD.encode(&header.kdf.salt).as_str()
    );
    assert_eq!(json["check"], STANDARD.encode(&header.check).as_str());
}

#[test]
fn the_passphrase_opens_in_any_unicode_form_and_no_other_does() {
    // "é" composed here, decomposed below.
    let (header, key) = create_vault_with_kdf("caf\u{e9}", M, T, 1).unwrap();
    let again = open_vault(&header, "cafe\u{301}").unwrap();
    assert_eq!(*again.to_base64(), *key.to_base64());
    assert_eq!(
        open_vault(&header, "cafe").unwrap_err(),
        SealError::WrongPassphrase
    );
    assert_eq!(
        open_vault(&header, "").unwrap_err(),
        SealError::EmptyPassphrase
    );
    assert_eq!(create_vault("").unwrap_err(), SealError::EmptyPassphrase);
}

#[test]
fn a_header_outside_the_bounds_is_refused_before_any_derivation() {
    let (header, key) = create_vault_with_kdf("p", M, T, 1).unwrap();
    for (m, t, p) in [
        (M - 1, T, 1),
        (8, T, 1),
        (1024 * 1024 + 1, T, 1),
        (u32::MAX, u32::MAX, u32::MAX),
        (M, 1, 1),
        (M, 11, 1),
        (M, T, 0),
        (M, T, 17),
    ] {
        let mut bad = header.clone();
        (bad.kdf.m_kib, bad.kdf.t, bad.kdf.p) = (m, t, p);
        let weak = SealError::WeakHeader;
        assert_eq!(
            VaultHeader::parse(&bad.to_bytes()),
            Err(weak),
            "{m} {t} {p}"
        );
        assert_eq!(open_vault(&bad, "p").unwrap_err(), weak);
        assert_eq!(check_key(&bad, &key), Err(weak));
        assert_eq!(create_vault_with_kdf("p", m, t, p).unwrap_err(), weak);
    }
}

#[test]
fn foreign_damaged_and_newer_headers() {
    let (header, key) = create_vault_with_kdf("p", M, T, 1).unwrap();
    let parse = |edit: &dyn Fn(&mut serde_json::Value)| {
        let mut json: serde_json::Value = serde_json::from_slice(&header.to_bytes()).unwrap();
        edit(&mut json);
        VaultHeader::parse(json.to_string().as_bytes())
    };
    assert_eq!(parse(&|_| {}), Ok(header.clone()));
    assert_eq!(
        parse(&|j| j["version"] = 2.into()),
        Err(SealError::NewerFormat)
    );
    // A newer version may drop or reshape every other field.
    assert_eq!(
        VaultHeader::parse(br#"{"format":"crastum-sync","version":9}"#),
        Err(SealError::NewerFormat)
    );
    let corrupt = Err(SealError::Corrupt);
    assert_eq!(parse(&|j| j["format"] = "other".into()), corrupt);
    assert_eq!(parse(&|j| j["kdf"]["alg"] = "argon2i".into()), corrupt);
    assert_eq!(parse(&|j| j["kdf"]["salt"] = "AAAA".into()), corrupt);
    assert_eq!(parse(&|j| j["kdf"]["salt"] = "***".into()), corrupt);
    assert_eq!(parse(&|j| j["vault_id"] = "".into()), corrupt);
    assert_eq!(parse(&|j| j["vault_id"] = "a\u{0}b".into()), corrupt);
    assert_eq!(parse(&|j| j["pad"] = "x".repeat(17 * 1024).into()), corrupt);
    assert_eq!(VaultHeader::parse(b"not json"), corrupt);

    // Tampering that parses but must not open.
    let mut other = header.clone();
    other.vault_id = "another".into();
    assert_eq!(check_key(&other, &key), Err(SealError::WrongPassphrase));
    let mut flipped = header.clone();
    *flipped.check.last_mut().unwrap() ^= 1;
    assert_eq!(check_key(&flipped, &key), Err(SealError::WrongPassphrase));
    let mut magic = header.clone();
    magic.check[0] ^= 1;
    assert_eq!(check_key(&magic, &key), Err(SealError::Corrupt));
    let mut newer = header.clone();
    newer.check[4] = 2;
    assert_eq!(check_key(&newer, &key), Err(SealError::NewerFormat));
    // A sealed object of this vault that is not the constant.
    let mut wrong = header.clone();
    wrong.check = seal(&key, &header.vault_id, HEADER_NAME, b"something").unwrap();
    assert_eq!(check_key(&wrong, &key), Err(SealError::Corrupt));
}

#[test]
fn an_object_opens_only_unchanged_and_in_its_own_place() {
    let k = key(1);
    let sealed = seal(&k, VAULT, NAME, b"learner data").unwrap();
    assert_eq!(open(&k, VAULT, NAME, &sealed).unwrap(), b"learner data");
    assert!(!sealed.windows(7).any(|w| w == b"learner"));

    let corrupt = Err(SealError::Corrupt);
    assert_eq!(open(&k, VAULT, "ops/d/other", &sealed), corrupt);
    assert_eq!(open(&k, "vault-2", NAME, &sealed), corrupt);
    // Moving a byte between the two names must not go unnoticed.
    assert_eq!(open(&k, "vault-1o", &NAME[1..], &sealed), corrupt);
    assert_eq!(open(&key(2), VAULT, NAME, &sealed), corrupt);

    // Every byte: magic, format byte, salt, ciphertext, tag.
    for i in 0..sealed.len() {
        let mut bad = sealed.clone();
        bad[i] ^= 1;
        let want = if i == 4 {
            SealError::NewerFormat
        } else {
            SealError::Corrupt
        };
        assert_eq!(open(&k, VAULT, NAME, &bad), Err(want), "byte {i}");
    }
    for len in 0..sealed.len() {
        assert_eq!(open(&k, VAULT, NAME, &sealed[..len]), corrupt, "len {len}");
    }
    let mut longer = sealed.clone();
    longer.push(0);
    assert_eq!(open(&k, VAULT, NAME, &longer), corrupt);

    let empty = seal(&k, VAULT, NAME, b"").unwrap();
    assert_eq!(open(&k, VAULT, NAME, &empty).unwrap(), b"");
}

#[test]
fn two_seals_of_one_text_share_nothing() {
    let k = key(3);
    let a = seal(&k, VAULT, NAME, b"same text").unwrap();
    let b = seal(&k, VAULT, NAME, b"same text").unwrap();
    assert_ne!(a[5..37], b[5..37], "salt");
    assert_ne!(a[37..], b[37..], "ciphertext");
}

/// The layout written down in docs/sync.md, opened with the primitives alone, so that a
/// change of format cannot pass unnoticed.
#[test]
fn the_format_is_the_documented_one() {
    let k = key(7);
    let sealed = seal(&k, VAULT, NAME, b"payload").unwrap();
    assert_eq!(&sealed[..5], b"CRSY\x01");
    assert_eq!(sealed.len(), 5 + 32 + 7 + 16);
    let mut okm = [0u8; 44];
    Hkdf::<Sha256>::new(Some(&sealed[5..37]), &[7; 32])
        .expand(b"crastum-sync/1 object", &mut okm)
        .unwrap();
    let cipher = ChaCha20Poly1305::new_from_slice(&okm[..32]).unwrap();
    let aad = [
        b"CRSY\x01".as_slice(),
        VAULT.as_bytes(),
        b"\0",
        NAME.as_bytes(),
    ]
    .concat();
    let plain = cipher
        .decrypt(
            okm[32..].try_into().unwrap(),
            Payload {
                msg: &sealed[37..],
                aad: &aad,
            },
        )
        .unwrap();
    assert_eq!(plain, b"payload");
}

#[test]
fn a_key_round_trips_and_never_prints() {
    let k = key(0x41);
    let text = k.to_base64();
    assert_eq!(*VaultKey::from_base64(&text).unwrap().to_base64(), *text);
    let shown = format!("{k:?}");
    assert!(
        !shown.contains(text.as_str()) && !shown.contains("65"),
        "{shown}"
    );
    for bad in ["", "AAAA", "not base64!", &STANDARD.encode([0; 33])] {
        assert_eq!(VaultKey::from_base64(bad).unwrap_err(), SealError::Corrupt);
    }
}
