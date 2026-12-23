//! AWS Signature Version 4, header form, service `s3`.

use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

const ALGORITHM: &str = "AWS4-HMAC-SHA256";

/// The characters SigV4 leaves as they are.
pub(super) fn is_unreserved(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~')
}

/// S3 wants every other byte as `%XX`; in a path the `/` stays.
pub(super) fn uri_encode(text: &str, keep_slash: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if is_unreserved(b) || (keep_slash && b == b'/') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Encoded and sorted; used both in the URL and in the signature.
pub(super) fn canonical_query(params: &[(&str, &str)]) -> String {
    let mut pairs: Vec<(String, String)> = params
        .iter()
        .map(|(k, v)| (uri_encode(k, false), uri_encode(v, false)))
        .collect();
    pairs.sort();
    pairs
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&")
}

/// A request as it is signed.
pub(super) struct Canonical<'a> {
    pub method: &'a str,
    /// Already URI-encoded.
    pub path: &'a str,
    /// From `canonical_query`.
    pub query: &'a str,
    /// Lowercase names; every one of them is signed.
    pub headers: &'a [(&'a str, &'a str)],
    pub payload_hash: &'a str,
}

impl Canonical<'_> {
    /// The canonical request and the list of signed headers.
    pub(super) fn request(&self) -> (String, String) {
        let mut headers = self.headers.to_vec();
        headers.sort_unstable();
        let lines: String = headers
            .iter()
            .map(|(name, value)| format!("{name}:{}\n", value.trim()))
            .collect();
        let names = headers
            .iter()
            .map(|(name, _)| *name)
            .collect::<Vec<_>>()
            .join(";");
        let text = format!(
            "{}\n{}\n{}\n{lines}\n{names}\n{}",
            self.method, self.path, self.query, self.payload_hash
        );
        (text, names)
    }

    /// The value of the `Authorization` header.
    pub(super) fn authorization(
        &self,
        amz_date: &str,
        region: &str,
        access_key_id: &str,
        secret: &str,
    ) -> Option<String> {
        let (request, names) = self.request();
        let to_sign = string_to_sign(&request, amz_date, region)?;
        let signature = signature(secret, amz_date, region, &to_sign)?;
        let scope = scope(amz_date, region)?;
        Some(format!(
            "{ALGORITHM} Credential={access_key_id}/{scope},SignedHeaders={names},Signature={signature}"
        ))
    }
}

fn scope(amz_date: &str, region: &str) -> Option<String> {
    Some(format!("{}/{region}/s3/aws4_request", amz_date.get(..8)?))
}

pub(super) fn string_to_sign(
    canonical_request: &str,
    amz_date: &str,
    region: &str,
) -> Option<String> {
    let scope = scope(amz_date, region)?;
    let hash = crate::hex(&Sha256::digest(canonical_request.as_bytes()));
    Some(format!("{ALGORITHM}\n{amz_date}\n{scope}\n{hash}"))
}

pub(super) fn signature(
    secret: &str,
    amz_date: &str,
    region: &str,
    string_to_sign: &str,
) -> Option<String> {
    let mut start = Zeroizing::new(String::with_capacity(4 + secret.len()));
    start.push_str("AWS4");
    start.push_str(secret);
    let date = hmac(start.as_bytes(), amz_date.get(..8)?)?;
    let region = hmac(&date[..], region)?;
    let service = hmac(&region[..], "s3")?;
    let signing = hmac(&service[..], "aws4_request")?;
    Some(crate::hex(&hmac(&signing[..], string_to_sign)?[..]))
}

fn hmac(key: &[u8], data: &str) -> Option<Zeroizing<[u8; 32]>> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).ok()?;
    mac.update(data.as_bytes());
    Some(Zeroizing::new(mac.finalize().into_bytes().into()))
}

/// `20130524T000000Z` of a Unix time.
pub(super) fn amz_date(time: i64) -> String {
    let (year, month, day) = civil_from_days(time.div_euclid(86_400));
    let seconds = time.rem_euclid(86_400);
    format!(
        "{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// The Unix time of a `Date` header such as `Fri, 24 May 2013 00:00:00 GMT`.
pub(super) fn parse_http_date(text: &str) -> Option<i64> {
    let mut parts = text.split_once(", ")?.1.split(' ');
    let mut next = || parts.next();
    let day: i64 = next()?.parse().ok()?;
    let name = next()?;
    let month = (1..).zip(MONTHS).find(|(_, m)| *m == name)?.0;
    let year: i64 = next()?.parse().ok()?;
    let mut clock = next()?.split(':').map(|n| n.parse::<i64>().ok());
    let (hour, minute, second) = (clock.next()??, clock.next()??, clock.next()??);
    let sane = next()? == "GMT"
        && (1970..=9999).contains(&year)
        && (1..=31).contains(&day)
        && (0..24).contains(&hour)
        && (0..60).contains(&minute)
        && (0..=60).contains(&second);
    sane.then(|| days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second)
}

// The two calendar conversions are Howard Hinnant's (years start in March).

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = year - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let yoe = year.rem_euclid(400);
    let doy = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    //! Expected values are copied from the AWS documentation, "Signature Calculations for
    //! the Authorization Header: Transferring Payload in a Single Chunk", examples
    //! (docs.aws.amazon.com/AmazonS3/latest/developerguide/sig-v4-header-based-auth.html).

    use super::*;

    const KEY: &str = "AKIAIOSFODNN7EXAMPLE";
    const SECRET: &str = "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY";
    const DATE: &str = "20130524T000000Z";
    const HOST: &str = "examplebucket.s3.amazonaws.com";
    const EMPTY: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

    fn check(request: &Canonical<'_>, canonical: &str, hash: &str, signed: &str, sig: &str) {
        let (text, names) = request.request();
        assert_eq!(text, canonical);
        assert_eq!(names, signed);
        let to_sign = string_to_sign(&text, DATE, "us-east-1").unwrap();
        assert_eq!(
            to_sign,
            format!("AWS4-HMAC-SHA256\n{DATE}\n20130524/us-east-1/s3/aws4_request\n{hash}")
        );
        assert_eq!(signature(SECRET, DATE, "us-east-1", &to_sign).unwrap(), sig);
        assert_eq!(
            request
                .authorization(DATE, "us-east-1", KEY, SECRET)
                .unwrap(),
            format!(
                "AWS4-HMAC-SHA256 Credential={KEY}/20130524/us-east-1/s3/aws4_request,SignedHeaders={signed},Signature={sig}"
            )
        );
    }

    #[test]
    fn aws_get_object_with_range() {
        let request = Canonical {
            method: "GET",
            path: "/test.txt",
            query: "",
            headers: &[
                ("host", HOST),
                ("range", "bytes=0-9"),
                ("x-amz-content-sha256", EMPTY),
                ("x-amz-date", DATE),
            ],
            payload_hash: EMPTY,
        };
        check(
            &request,
            "GET\n/test.txt\n\nhost:examplebucket.s3.amazonaws.com\nrange:bytes=0-9\nx-amz-content-sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\nx-amz-date:20130524T000000Z\n\nhost;range;x-amz-content-sha256;x-amz-date\ne3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            "7344ae5b7ee6c3e7e6b0fe0640412a37625d1fbfff95c48bbb2dc43964946972",
            "host;range;x-amz-content-sha256;x-amz-date",
            "f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41",
        );
    }

    #[test]
    fn aws_put_object() {
        let hash = crate::hex(&Sha256::digest(b"Welcome to Amazon S3."));
        assert_eq!(
            hash,
            "44ce7dd67c959e0d3524ffac1771dfbba87d2b6b4b4e99e42034a8b803f8b072"
        );
        let path = format!("/{}", uri_encode("test$file.text", true));
        let request = Canonical {
            method: "PUT",
            path: &path,
            query: "",
            headers: &[
                ("date", "Fri, 24 May 2013 00:00:00 GMT"),
                ("host", HOST),
                ("x-amz-content-sha256", &hash),
                ("x-amz-date", DATE),
                ("x-amz-storage-class", "REDUCED_REDUNDANCY"),
            ],
            payload_hash: &hash,
        };
        check(
            &request,
            "PUT\n/test%24file.text\n\ndate:Fri, 24 May 2013 00:00:00 GMT\nhost:examplebucket.s3.amazonaws.com\nx-amz-content-sha256:44ce7dd67c959e0d3524ffac1771dfbba87d2b6b4b4e99e42034a8b803f8b072\nx-amz-date:20130524T000000Z\nx-amz-storage-class:REDUCED_REDUNDANCY\n\ndate;host;x-amz-content-sha256;x-amz-date;x-amz-storage-class\n44ce7dd67c959e0d3524ffac1771dfbba87d2b6b4b4e99e42034a8b803f8b072",
            "9e0e90d9c76de8fa5b200d8c849cd5b8dc7a3be3951ddb7f6a76b4158342019d",
            "date;host;x-amz-content-sha256;x-amz-date;x-amz-storage-class",
            "98ad721746da40c64f1a55b78f14c238d841ea1380cd77a1b5971af0ece108bd",
        );
    }

    fn bucket_get<'a>(query: &'a str, headers: &'a [(&'a str, &'a str)]) -> Canonical<'a> {
        Canonical {
            method: "GET",
            path: "/",
            query,
            headers,
            payload_hash: EMPTY,
        }
    }

    const PLAIN: [(&str, &str); 3] = [
        ("host", HOST),
        ("x-amz-content-sha256", EMPTY),
        ("x-amz-date", DATE),
    ];

    #[test]
    fn aws_get_bucket_lifecycle() {
        let query = canonical_query(&[("lifecycle", "")]);
        check(
            &bucket_get(&query, &PLAIN),
            "GET\n/\nlifecycle=\nhost:examplebucket.s3.amazonaws.com\nx-amz-content-sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\nx-amz-date:20130524T000000Z\n\nhost;x-amz-content-sha256;x-amz-date\ne3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            "9766c798316ff2757b517bc739a67f6213b4ab36dd5da2f94eaebf79c77395ca",
            "host;x-amz-content-sha256;x-amz-date",
            "fea454ca298b7da1c68078a5d1bdbfbbe0d65c699e0f91ac7a200a0136783543",
        );
    }

    #[test]
    fn aws_list_objects() {
        let query = canonical_query(&[("prefix", "J"), ("max-keys", "2")]);
        check(
            &bucket_get(&query, &PLAIN),
            "GET\n/\nmax-keys=2&prefix=J\nhost:examplebucket.s3.amazonaws.com\nx-amz-content-sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\nx-amz-date:20130524T000000Z\n\nhost;x-amz-content-sha256;x-amz-date\ne3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            "df57d21db20da04d7fa30298dd4488ba3a2b47ca3a489c74750e0f1e7df1b9b7",
            "host;x-amz-content-sha256;x-amz-date",
            "34b48302e7b5fa45bde8084f4b7868a86f0a534bc59db6670ed5711ef69dc6f7",
        );
    }

    #[test]
    fn encoding() {
        assert_eq!(uri_encode("a b/c+d=é~.", true), "a%20b/c%2Bd%3D%C3%A9~.");
        assert_eq!(uri_encode("ops/x", false), "ops%2Fx");
    }

    /// Unix times taken from `date -u`.
    #[test]
    fn calendar() {
        assert_eq!(amz_date(0), "19700101T000000Z");
        assert_eq!(amz_date(1_369_353_600), DATE);
        assert_eq!(amz_date(1_709_251_199), "20240229T235959Z");
        assert_eq!(
            parse_http_date("Fri, 24 May 2013 00:00:00 GMT"),
            Some(1_369_353_600)
        );
        assert_eq!(
            parse_http_date("Thu, 29 Feb 2024 23:59:59 GMT"),
            Some(1_709_251_199)
        );
        for bad in [
            "",
            "Fri, 24 May 2013",
            "Fri, 24 Foo 2013 00:00:00 GMT",
            "Fri, 99 May 2013 00:00:00 GMT",
            "Fri, 24 May 99999999999999999 00:00:00 GMT",
            "Fri, 24 May 2013 00:00:00 CET",
        ] {
            assert_eq!(parse_http_date(bad), None, "{bad}");
        }
    }
}
