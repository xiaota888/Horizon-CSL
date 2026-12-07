// SPDX-License-Identifier: GPL-3.0-only
use super::{Lease, WorkerId};
use crate::error::{Error, Result};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::io::{BufRead, Read};

pub(super) const VERSION: &str = "1";
pub(super) const MAX_FRAME: usize = 96 * 1024;
pub(super) const MAX_RESOURCE: usize = 64 * 1024;

pub(super) fn read_frame(input: &mut impl BufRead) -> Result<Option<String>> {
    let mut bytes = Vec::new();
    input
        .take(MAX_FRAME as u64 + 1)
        .read_until(b'\n', &mut bytes)?;
    if bytes.is_empty() {
        return Ok(None);
    }
    if bytes.len() > MAX_FRAME || bytes.pop() != Some(b'\n') || !bytes.is_ascii() {
        return Err(Error::Invalid(
            "invalid or oversized Java Worker frame".into(),
        ));
    }
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|e| Error::Invalid(e.to_string()))
}

pub(super) fn header(lease: &Lease, worker: WorkerId, id: u64, op: &str) -> String {
    format!(
        "CSLJ\t{VERSION}\t{worker}\t{}\t{}\t{id}\t{op}",
        lease.generation, lease.id
    )
}

pub(super) enum Reply {
    Ok(Vec<String>),
    Error { code: String, detail: String },
}

pub(super) fn reply(frame: &str, expected: &str) -> Result<Reply> {
    let body = frame
        .strip_prefix(expected)
        .and_then(|s| s.strip_prefix('\t'))
        .ok_or_else(|| {
            Error::Invalid("Java Worker response correlation or version mismatch".into())
        })?;
    let mut fields = body.split('\t');
    match fields.next() {
        Some("ok") => Ok(Reply::Ok(fields.map(str::to_owned).collect())),
        Some("error") => {
            let fields = fields.collect::<Vec<_>>();
            if let [code, detail] = fields.as_slice()
                && !code.is_empty()
                && code.len() <= 32
                && code.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
            {
                let detail = decode_text(detail, 512)?.unwrap_or_default();
                return Ok(Reply::Error {
                    code: (*code).into(),
                    detail,
                });
            }
            Err(Error::Invalid("invalid Java Worker error envelope".into()))
        }
        _ => Err(Error::Invalid("invalid Java Worker response status".into())),
    }
}

pub(super) fn decode_text(text: &str, max: usize) -> Result<Option<String>> {
    if text == "-" {
        return Ok(None);
    }
    let bytes = decode_bytes(text, max)?;
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| Error::Invalid("Java Worker field is not UTF-8".into()))
}

pub(super) fn decode_bytes(text: &str, max: usize) -> Result<Vec<u8>> {
    let decoded = STANDARD
        .decode(text)
        .map_err(|_| Error::Invalid("invalid Java Worker base64 field".into()))?;
    if decoded.len() > max {
        return Err(Error::Invalid("Java Worker field exceeds its limit".into()));
    }
    Ok(decoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_limit_truncation_and_correlation() {
        assert!(read_frame(&mut &vec![b'x'; MAX_FRAME + 1][..]).is_err());
        assert!(read_frame(&mut &b"partial"[..]).is_err());
        assert!(read_frame(&mut &b"\xff\n"[..]).is_err());
        assert_eq!(read_frame(&mut &b""[..]).unwrap(), None);
        let header = "CSLJ\t1\tinstance\tgeneration\tfixture\t5\tPROFILE";
        for wrong in [
            header.replace("\t1\t", "\t2\t"),
            header.replace("\t5\t", "\t50\t"),
            header.replace("generation", "old-generation"),
            header.replace("instance", "old-instance"),
            header.replace("PROFILE", "RESOURCE"),
        ] {
            assert!(reply(&format!("{wrong}\tok"), header).is_err());
        }
        assert!(
            matches!(reply(&format!("{header}\tok\tempty"), header), Ok(Reply::Ok(fields)) if fields == ["empty"])
        );
        assert!(
            matches!(reply(&format!("{header}\terror\tcallback\tZGV0YWls"), header), Ok(Reply::Error { code, detail }) if code == "callback" && detail == "detail")
        );
        assert!(reply(&format!("{header}\terror\tcallback\t%%%"), header).is_err());
    }
}
