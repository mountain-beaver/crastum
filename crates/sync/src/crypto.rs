//! Encryption (docs/sync.md, "Encryption"). The master key is Argon2id over the passphrase;
//! every object gets its own key and nonce from HKDF over a random salt, so no nonce can
//! repeat under a key. The object's name and the vault are authenticated with it.

use std::fmt;

use argon2::{Algorithm, Argon2, Params, Version};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use hkdf::Hkdf;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use unicode_normalization::UnicodeNormalization;
/// Text or bytes wiped on drop.
pub use zeroize::Zeroizing;

/// Name of the plain header object in the bucket.
pub const HEADER_NAME: &str = "crastum-sync.json";

const FORMAT: &str = "crastum-sync";
const VERSION: u32 = 1;
const KDF_ALG: &str = "argon2id";
const MAX_HEADER: usize = 16 * 1024;

/// What `create_vault` asks for.
const M_KIB: u32 = 64 * 1024;
const T: u32 = 3;
const P: u32 = 4;

/// What a header may ask for. The floor stops a planted header from weakening the key, the
/// ceiling stops it from exhausting the computer.
const M_KIB_RANGE: std::ops::RangeInclusive<u32> = 19 * 1024..=1024 * 1024;
const T_RANGE: std::ops::RangeInclusive<u32> = 2..=10;
const P_RANGE: std::ops::RangeInclusive<u32> = 1..=16;

const PASS_SALT_LEN: usize = 16;
const KEY_LEN: usize = 32;
const NONCE_LEN: usize = 12;
const TAG_LEN: usize = 16;

const MAGIC: &[u8; 4] = b"CRSY";
const OBJECT_FORMAT: u8 = 1;
const OBJECT_SALT_LEN: usize = 32;
const OBJECT_INFO: &[u8] = b"crastum-sync/1 object";
/// The constant sealed into the header's `check`.
const CHECK: &[u8] = b"crastum-sync/1 check";

/// Why sealing or opening failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SealError {
    /// A version or format byte this build does not know.
    #[error("written by a newer Crastum")]
    NewerFormat,
    /// Damaged, renamed or foreign data.
    #[error("the data is damaged, renamed or from another vault")]
    Corrupt,
    /// The header's `check` does not open with this passphrase or key.
    #[error("wrong passphrase")]
    WrongPassphrase,
    /// The header asks for a key derivation outside the accepted bounds.
    #[error("the key derivation settings are outside the accepted range")]
    WeakHeader,
    /// An empty passphrase.
    #[error("the passphrase is empty")]
    EmptyPassphrase,
    /// The system gave no random bytes.
    #[error("the system random generator failed")]
    Random,
}

impl SealError {
    /// Stable code (docs/sync.md, "Failures").
    pub fn code(self) -> &'static str {
        match self {
            SealError::NewerFormat => "newer_format",
            SealError::Corrupt | SealError::WeakHeader => "corrupt_object",
            SealError::WrongPassphrase => "wrong_passphrase",
            SealError::EmptyPassphrase => "empty_passphrase",
            SealError::Random => "unexpected",
        }
    }
}

/// The JSON of `crastum-sync.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultHeader {
    /// `crastum-sync`.
    pub format: String,
    /// 1.
    pub version: u32,
    /// Random identity of the vault.
    pub vault_id: String,
    /// How the master key is derived.
    pub kdf: Kdf,
    /// A sealed constant that tells whether a passphrase is right.
    #[serde(with = "base64_bytes")]
    pub check: Vec<u8>,
}

/// Key derivation settings of a header.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kdf {
    /// `argon2id`.
    pub alg: String,
    /// Memory in KiB.
    pub m_kib: u32,
    /// Passes.
    pub t: u32,
    /// Lanes.
    pub p: u32,
    /// Salt of the passphrase.
    #[serde(with = "base64_bytes")]
    pub salt: Vec<u8>,
}

impl VaultHeader {
    /// Reads and validates a header from the bucket.
    pub fn parse(bytes: &[u8]) -> Result<VaultHeader, SealError> {
        /// Read first: a newer version may have other fields.
        #[derive(Deserialize)]
        struct Probe {
            format: String,
            version: u64,
        }
        if bytes.len() > MAX_HEADER {
            return Err(SealError::Corrupt);
        }
        let probe: Probe = serde_json::from_slice(bytes).map_err(|_| SealError::Corrupt)?;
        if probe.format != FORMAT {
            return Err(SealError::Corrupt);
        }
        if probe.version != u64::from(VERSION) {
            return Err(SealError::NewerFormat);
        }
        let header: VaultHeader = serde_json::from_slice(bytes).map_err(|_| SealError::Corrupt)?;
        header.validate()?;
        Ok(header)
    }

    /// The bytes to store in the bucket.
    pub fn to_bytes(&self) -> Vec<u8> {
        // Strings, numbers and base64 only: serialization has nothing to fail on.
        serde_json::to_vec(self).unwrap_or_default()
    }

    /// Repeated before every use: the fields are public.
    fn validate(&self) -> Result<(), SealError> {
        if self.format != FORMAT {
            return Err(SealError::Corrupt);
        }
        if self.version != VERSION {
            return Err(SealError::NewerFormat);
        }
        let id_ok = (1..=64).contains(&self.vault_id.len())
            && self
                .vault_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if !id_ok {
            return Err(SealError::Corrupt);
        }
        self.kdf.validate()
    }
}

impl Kdf {
    fn validate(&self) -> Result<(), SealError> {
        if self.alg != KDF_ALG || self.salt.len() != PASS_SALT_LEN {
            return Err(SealError::Corrupt);
        }
        if M_KIB_RANGE.contains(&self.m_kib)
            && T_RANGE.contains(&self.t)
            && P_RANGE.contains(&self.p)
        {
            Ok(())
        } else {
            Err(SealError::WeakHeader)
        }
    }
}

/// The master key. Wiped on drop; never printed.
pub struct VaultKey(Zeroizing<[u8; KEY_LEN]>);

impl fmt::Debug for VaultKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("VaultKey(***)")
    }
}

impl VaultKey {
    /// For the OS keyring.
    pub fn to_base64(&self) -> Zeroizing<String> {
        // Sized up front so that no reallocation leaves a copy behind.
        let mut text = Zeroizing::new(String::with_capacity(KEY_LEN * 2));
        STANDARD.encode_string(&self.0[..], &mut text);
        text
    }

    /// From the OS keyring.
    pub fn from_base64(text: &str) -> Result<VaultKey, SealError> {
        let bytes = Zeroizing::new(STANDARD.decode(text).map_err(|_| SealError::Corrupt)?);
        if bytes.len() != KEY_LEN {
            return Err(SealError::Corrupt);
        }
        let mut key = Zeroizing::new([0u8; KEY_LEN]);
        key.copy_from_slice(&bytes);
        Ok(VaultKey(key))
    }
}

/// A new vault: the header to upload and the key that belongs to it.
pub fn create_vault(passphrase: &str) -> Result<(VaultHeader, VaultKey), SealError> {
    create_vault_with_kdf(passphrase, M_KIB, T, P)
}

/// `create_vault` with other costs, for tests that cannot afford the full ones. The bounds
/// apply here as everywhere, so this cannot make a header that a reader would refuse.
#[doc(hidden)]
pub fn create_vault_with_kdf(
    passphrase: &str,
    m_kib: u32,
    t: u32,
    p: u32,
) -> Result<(VaultHeader, VaultKey), SealError> {
    let mut salt = vec![0u8; PASS_SALT_LEN];
    random(&mut salt)?;
    let vault_id = random_id()?;
    let kdf = Kdf {
        alg: KDF_ALG.to_owned(),
        m_kib,
        t,
        p,
        salt,
    };
    kdf.validate()?;
    let key = derive(passphrase, &kdf)?;
    let check = seal(&key, &vault_id, HEADER_NAME, CHECK)?;
    let header = VaultHeader {
        format: FORMAT.to_owned(),
        version: VERSION,
        vault_id,
        kdf,
        check,
    };
    Ok((header, key))
}

/// Derives the key of an existing vault. Slow by design: do not call it on an async thread.
pub fn open_vault(header: &VaultHeader, passphrase: &str) -> Result<VaultKey, SealError> {
    header.validate()?;
    let key = derive(passphrase, &header.kdf)?;
    check_key(header, &key)?;
    Ok(key)
}

/// Whether `key` belongs to this vault. Called before anything else is read or written.
pub fn check_key(header: &VaultHeader, key: &VaultKey) -> Result<(), SealError> {
    header.validate()?;
    let (salt, body) = split(&header.check)?;
    match decrypt(key, salt, body, &header.vault_id, HEADER_NAME)? {
        None => Err(SealError::WrongPassphrase),
        Some(plain) if plain == CHECK => Ok(()),
        Some(_) => Err(SealError::Corrupt),
    }
}

/// Encrypts one object: `CRSY`, format byte, salt, ciphertext with tag.
pub fn seal(
    key: &VaultKey,
    vault_id: &str,
    object_name: &str,
    plaintext: &[u8],
) -> Result<Vec<u8>, SealError> {
    let mut salt = [0u8; OBJECT_SALT_LEN];
    random(&mut salt)?;
    let (cipher, nonce) = object_cipher(key, &salt)?;
    let aad = aad(vault_id, object_name);
    let body = cipher
        .encrypt(
            &nonce,
            Payload {
                msg: plaintext,
                aad: &aad,
            },
        )
        .map_err(|_| SealError::Corrupt)?;
    let mut sealed = Vec::with_capacity(MAGIC.len() + 1 + salt.len() + body.len());
    sealed.extend_from_slice(MAGIC);
    sealed.push(OBJECT_FORMAT);
    sealed.extend_from_slice(&salt);
    sealed.extend_from_slice(&body);
    Ok(sealed)
}

/// Opens an object sealed for exactly this vault and name.
pub fn open(
    key: &VaultKey,
    vault_id: &str,
    object_name: &str,
    sealed: &[u8],
) -> Result<Vec<u8>, SealError> {
    let (salt, body) = split(sealed)?;
    decrypt(key, salt, body, vault_id, object_name)?.ok_or(SealError::Corrupt)
}

/// The salt and the ciphertext of a sealed object.
fn split(sealed: &[u8]) -> Result<(&[u8], &[u8]), SealError> {
    let rest = sealed
        .strip_prefix(MAGIC.as_slice())
        .ok_or(SealError::Corrupt)?;
    let (&format, rest) = rest.split_first().ok_or(SealError::Corrupt)?;
    if format != OBJECT_FORMAT {
        return Err(SealError::NewerFormat);
    }
    let (salt, body) = rest
        .split_at_checked(OBJECT_SALT_LEN)
        .ok_or(SealError::Corrupt)?;
    if body.len() < TAG_LEN {
        return Err(SealError::Corrupt);
    }
    Ok((salt, body))
}

/// `None` when the tag does not match; the caller knows what that means.
fn decrypt(
    key: &VaultKey,
    salt: &[u8],
    body: &[u8],
    vault_id: &str,
    object_name: &str,
) -> Result<Option<Vec<u8>>, SealError> {
    let (cipher, nonce) = object_cipher(key, salt)?;
    let aad = aad(vault_id, object_name);
    Ok(cipher
        .decrypt(
            &nonce,
            Payload {
                msg: body,
                aad: &aad,
            },
        )
        .ok())
}

fn object_cipher(key: &VaultKey, salt: &[u8]) -> Result<(ChaCha20Poly1305, Nonce), SealError> {
    let mut okm = Zeroizing::new([0u8; KEY_LEN + NONCE_LEN]);
    // The lengths are constants, so none of these can fail.
    Hkdf::<Sha256>::new(Some(salt), &key.0[..])
        .expand(OBJECT_INFO, &mut okm[..])
        .map_err(|_| SealError::Corrupt)?;
    let (cipher_key, nonce) = okm.split_at(KEY_LEN);
    let cipher = ChaCha20Poly1305::new_from_slice(cipher_key).map_err(|_| SealError::Corrupt)?;
    let nonce = Nonce::try_from(nonce).map_err(|_| SealError::Corrupt)?;
    Ok((cipher, nonce))
}

/// Magic, format byte, vault id, name. The zero byte keeps the last two apart: neither a
/// vault id nor an object name contains one.
fn aad(vault_id: &str, object_name: &str) -> Vec<u8> {
    [
        MAGIC.as_slice(),
        &[OBJECT_FORMAT],
        vault_id.as_bytes(),
        &[0],
        object_name.as_bytes(),
    ]
    .concat()
}

fn derive(passphrase: &str, kdf: &Kdf) -> Result<VaultKey, SealError> {
    // NFC, so that the same words typed on another system give the same key. NFC grows
    // UTF-8 at most threefold: no reallocation, no forgotten copy.
    let mut normal = Zeroizing::new(String::with_capacity(passphrase.len().saturating_mul(3)));
    normal.extend(passphrase.nfc());
    if normal.is_empty() {
        return Err(SealError::EmptyPassphrase);
    }
    // Failure here means settings this computer cannot honour (memory above all).
    let params =
        Params::new(kdf.m_kib, kdf.t, kdf.p, Some(KEY_LEN)).map_err(|_| SealError::WeakHeader)?;
    let mut key = Zeroizing::new([0u8; KEY_LEN]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(normal.as_bytes(), &kdf.salt, &mut key[..])
        .map_err(|_| SealError::WeakHeader)?;
    Ok(VaultKey(key))
}

/// A random name (32 hexadecimal digits) for a device or a keyring entry.
pub fn random_id() -> Result<String, SealError> {
    let mut id = [0u8; 16];
    random(&mut id)?;
    Ok(crate::hex(&id))
}

fn random(bytes: &mut [u8]) -> Result<(), SealError> {
    getrandom::fill(bytes).map_err(|_| SealError::Random)
}

mod base64_bytes {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&STANDARD.encode(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(deserializer)?;
        STANDARD
            .decode(text)
            .map_err(|_| D::Error::custom("not base64"))
    }
}
