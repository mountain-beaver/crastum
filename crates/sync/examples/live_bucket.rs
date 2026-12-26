//! Manual check against a real test bucket; never part of a gate:
//! `cargo run -p atlas-sync --example live_bucket -- <file>`, where the file holds
//! `endpoint=`, `bucket=`, `region=`, `access_key_id=` and `secret_access_key=` lines.
//! Writes three small objects under `check/` and prints only names of steps and codes.

use atlas_sync::crypto::{create_vault, open, open_vault, seal};
use atlas_sync::s3::{Bucket, Credentials, Endpoint, PutOutcome, S3Error};

fn main() {
    let path = std::env::args().nth(1).expect("the settings file");
    let text = std::fs::read_to_string(path).expect("readable settings");
    let get = |name: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(name)?.strip_prefix('='))
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    let bucket = |name: &str, secret: String| {
        Bucket::new(
            Endpoint::parse(&get("endpoint")).expect("endpoint"),
            name,
            &get("region"),
            Credentials {
                access_key_id: get("access_key_id"),
                secret_access_key: secret,
            },
        )
        .expect("settings")
    };
    let runtime = tokio::runtime::Runtime::new().expect("runtime");
    runtime.block_on(async {
        let b = bucket(&get("bucket"), get("secret_access_key"));
        let (header, key) = create_vault("live check").expect("vault");
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_millis();
        let dir = format!("check/{stamp}/");
        let names: Vec<String> = (1..=3).map(|n| format!("{dir}{n}.bin.enc")).collect();
        for n in &names {
            let bytes = seal(&key, &header.vault_id, n, b"live").expect("seal");
            assert_eq!(b.put_new(n, &bytes).await, Ok(PutOutcome::Created));
            assert_eq!(b.put_new(n, b"other").await, Ok(PutOutcome::Exists));
        }
        println!("put_new: created, a second one refused");
        assert_eq!(b.list(&dir, None).await.as_ref(), Ok(&names));
        assert_eq!(
            b.list(&dir, Some(&names[1])).await,
            Ok(vec![names[2].clone()])
        );
        assert!(b.list_dirs("check/").await.expect("dirs").contains(&dir));
        println!("list: all, after a name, folders");
        let bytes = b
            .get(&names[0], 1 << 20)
            .await
            .expect("get")
            .expect("there");
        let again = open_vault(&header, "live check").expect("passphrase");
        assert_eq!(
            open(&again, &header.vault_id, &names[0], &bytes).expect("open"),
            b"live"
        );
        assert_eq!(b.get(&format!("{dir}none"), 10).await, Ok(None));
        println!("get: opens with the passphrase, a missing one is none");
        let wrong = bucket(&get("bucket"), "0".repeat(64));
        assert_eq!(wrong.list("ops/", None).await, Err(S3Error::AccessDenied));
        println!("wrong secret: access_denied");
        let other = bucket("crastum-no-such-bucket", get("secret_access_key"));
        println!(
            "another bucket: {:?}",
            other.list("ops/", None).await.map_err(S3Error::code)
        );
    });
}
