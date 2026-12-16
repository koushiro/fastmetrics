use std::time::Duration;

use prost::encoding::{self, WireType};

#[inline]
pub(super) fn uint64(buffer: &mut Vec<u8>, tag: u32, value: u64) {
    encoding::uint64::encode(tag, &value, buffer);
}

#[inline]
pub(super) fn int64(buffer: &mut Vec<u8>, tag: u32, value: i64) {
    encoding::int64::encode(tag, &value, buffer);
}

#[inline]
pub(super) fn enumeration(buffer: &mut Vec<u8>, tag: u32, value: i32) {
    encoding::int32::encode(tag, &value, buffer);
}

#[inline]
pub(super) fn double(buffer: &mut Vec<u8>, tag: u32, value: f64) {
    encoding::double::encode(tag, &value, buffer);
}

#[inline]
pub(super) fn string(buffer: &mut Vec<u8>, tag: u32, value: &str) {
    message(buffer, tag, value.as_bytes());
}

#[inline]
pub(super) fn uint64_len(tag: u32, value: u64) -> usize {
    encoding::uint64::encoded_len(tag, &value)
}

#[inline]
pub(super) fn int64_len(tag: u32, value: i64) -> usize {
    encoding::int64::encoded_len(tag, &value)
}

#[inline]
pub(super) fn double_len(tag: u32) -> usize {
    encoding::double::encoded_len(tag, &0.0)
}

#[inline]
pub(super) fn message_len(tag: u32, len: usize) -> usize {
    encoding::key_len(tag) + encoding::encoded_len_varint(len as u64) + len
}

#[inline]
pub(super) fn message_header(buffer: &mut Vec<u8>, tag: u32, len: usize) {
    encoding::encode_key(tag, WireType::LengthDelimited, buffer);
    encoding::encode_varint(len as u64, buffer);
}

#[inline]
pub(super) fn message(buffer: &mut Vec<u8>, tag: u32, payload: &[u8]) {
    message_header(buffer, tag, payload.len());
    buffer.extend_from_slice(payload);
}

#[inline]
pub(super) fn delimited(buffer: &mut Vec<u8>, payload: &[u8]) {
    encoding::encode_varint(payload.len() as u64, buffer);
    buffer.extend_from_slice(payload);
}

/// Encodes a [`Duration`] as a `google.protobuf.Timestamp` submessage.
pub(super) fn timestamp(buffer: &mut Vec<u8>, tag: u32, duration: Duration) {
    let seconds = duration.as_secs() as i64;
    let nanos = duration.subsec_nanos() as i32;
    let len = if seconds != 0 { encoding::int64::encoded_len(1, &seconds) } else { 0 }
        + if nanos != 0 { encoding::int32::encoded_len(2, &nanos) } else { 0 };
    message_header(buffer, tag, len);
    if seconds != 0 {
        encoding::int64::encode(1, &seconds, buffer);
    }
    if nanos != 0 {
        encoding::int32::encode(2, &nanos, buffer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, PartialEq, prost::Message)]
    struct Timestamp {
        #[prost(int64, tag = "1")]
        seconds: i64,
        #[prost(int32, tag = "2")]
        nanos: i32,
    }

    #[test]
    fn message_headers_match_runtime_encoding_at_length_boundaries() {
        for tag in [1, 15, 16, 2047, 2048, (1 << 29) - 1] {
            for len in [0, 1, 127, 128, 16383, 16384] {
                let payload = vec![0; len];
                let mut expected = Vec::new();
                encoding::bytes::encode(tag, &payload, &mut expected);
                let mut actual = Vec::new();
                message(&mut actual, tag, &payload);
                assert_eq!(actual, expected);
                assert_eq!(actual.len(), message_len(tag, len));
            }
        }
    }

    #[test]
    fn timestamp_matches_prost_message_encoding() {
        for duration in [
            Duration::ZERO,
            Duration::from_secs(123),
            Duration::new(0, 456),
            Duration::new(1_700_000_000, 123_456_789),
            Duration::MAX,
        ] {
            let expected_msg = Timestamp {
                seconds: duration.as_secs() as i64,
                nanos: duration.subsec_nanos() as i32,
            };
            let mut expected = Vec::new();
            encoding::message::encode(15, &expected_msg, &mut expected);

            let mut actual = Vec::new();
            timestamp(&mut actual, 15, duration);
            assert_eq!(actual, expected, "duration={duration:?}");
        }
    }
}
