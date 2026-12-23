//! Minimal Protocol Buffers binary wire-format primitives for Prometheus exposition.
//!
//! Only the wire types and scalar/delimited helpers needed by `io.prometheus.client` and
//! `google.protobuf.Timestamp` are implemented here, following the
//! [Protobuf Binary Wire Format](https://protobuf.dev/programming-guides/encoding/).

use std::time::Duration;

/// Protobuf wire types used by the Prometheus exposition schema.
#[repr(u8)]
#[derive(Clone, Copy)]
enum WireType {
    /// Variable-length integer (`int32`, `int64`, `uint64`, `enum`).
    Varint = 0,
    /// Fixed 64-bit little-endian value (`double`).
    SixtyFourBit = 1,
    /// Length-prefixed byte sequence (`string`, `bytes`, embedded messages).
    LengthDelimited = 2,
}

/// Appends a base-128 unsigned LEB128 varint to `buffer`.
///
/// 1-byte (`< 128`) and 2-byte (`< 16_384`) values are handled inline to cover field keys,
/// typical length prefixes, and common bucket counts without calling into the slow loop.
#[inline(always)]
fn encode_varint(buffer: &mut Vec<u8>, value: u64) {
    if value < 0x80 {
        buffer.push(value as u8);
    } else if value < 0x4000 {
        buffer.extend_from_slice(&[(value as u8) | 0x80, (value >> 7) as u8]);
    } else {
        encode_varint_slow(buffer, value);
    }
}

/// Out-of-line slow path for 3- to 10-byte varints (`value >= 16_384`).
#[cold]
#[inline(never)]
fn encode_varint_slow(buffer: &mut Vec<u8>, mut value: u64) {
    let mut buf = [0_u8; 10];
    let mut len = 0;
    while value >= 0x80 {
        buf[len] = (value as u8) | 0x80;
        value >>= 7;
        len += 1;
    }
    buf[len] = value as u8;
    buffer.extend_from_slice(&buf[..=len]);
}

/// Returns the encoded byte length (`1..=10`) of `value` as a base-128 varint.
#[inline(always)]
const fn varint_len(value: u64) -> usize {
    // `((bit_index * 9) + 73) / 64` is exact for all 64-bit values (1..=10 bytes).
    ((((value | 1).leading_zeros() ^ 63) * 9 + 73) >> 6) as usize
}

/// Appends a protobuf field key `(tag << 3) | wire_type` as a varint.
#[inline(always)]
fn encode_key(buffer: &mut Vec<u8>, tag: u32, wire_type: WireType) {
    encode_varint(buffer, ((tag as u64) << 3) | (wire_type as u64));
}

/// Returns the encoded byte length of a protobuf field key for `tag`.
#[inline(always)]
const fn key_len(tag: u32) -> usize {
    varint_len((tag as u64) << 3)
}

/// Encodes a `uint64` field (`tag` + varint `value`).
#[inline]
pub(super) fn uint64(buffer: &mut Vec<u8>, tag: u32, value: u64) {
    encode_key(buffer, tag, WireType::Varint);
    encode_varint(buffer, value);
}

/// Encodes an `int64` field (`tag` + two's-complement 64-bit varint `value`).
#[inline]
pub(super) fn int64(buffer: &mut Vec<u8>, tag: u32, value: i64) {
    encode_key(buffer, tag, WireType::Varint);
    encode_varint(buffer, value as u64);
}

/// Encodes an `enum` or `int32` field (`tag` + sign-extended 64-bit varint `value`).
///
/// Per the protobuf wire specification, negative `int32` / `enum` values are sign-extended
/// to 64 bits and therefore occupy 10 bytes on the wire.
#[inline]
pub(super) fn enumeration(buffer: &mut Vec<u8>, tag: u32, value: i32) {
    encode_key(buffer, tag, WireType::Varint);
    encode_varint(buffer, value as i64 as u64);
}

/// Encodes a `double` field (`tag` + 8-byte IEEE 754 little-endian `value`).
#[inline]
pub(super) fn double(buffer: &mut Vec<u8>, tag: u32, value: f64) {
    encode_key(buffer, tag, WireType::SixtyFourBit);
    buffer.extend_from_slice(&value.to_le_bytes());
}

/// Encodes a UTF-8 `string` field as a length-delimited byte payload.
#[inline]
pub(super) fn string(buffer: &mut Vec<u8>, tag: u32, value: &str) {
    message(buffer, tag, value.as_bytes());
}

/// Returns the encoded byte length of a `uint64` field.
#[inline]
pub(super) const fn uint64_len(tag: u32, value: u64) -> usize {
    key_len(tag) + varint_len(value)
}

/// Returns the encoded byte length of an `int64` field.
#[inline]
pub(super) const fn int64_len(tag: u32, value: i64) -> usize {
    key_len(tag) + varint_len(value as u64)
}

/// Returns the encoded byte length of a `double` field (`key_len(tag) + 8`).
#[inline]
pub(super) const fn double_len(tag: u32) -> usize {
    key_len(tag) + 8
}

/// Returns the encoded byte length of a length-delimited field with payload size `len`.
#[inline]
pub(super) const fn message_len(tag: u32, len: usize) -> usize {
    key_len(tag) + varint_len(len as u64) + len
}

/// Writes the key and varint byte-length prefix for a length-delimited field of size `len`.
#[inline]
pub(super) fn message_header(buffer: &mut Vec<u8>, tag: u32, len: usize) {
    encode_key(buffer, tag, WireType::LengthDelimited);
    encode_varint(buffer, len as u64);
}

/// Encodes a length-delimited field (`tag` + length varint + raw `payload` bytes).
#[inline]
pub(super) fn message(buffer: &mut Vec<u8>, tag: u32, payload: &[u8]) {
    message_header(buffer, tag, payload.len());
    buffer.extend_from_slice(payload);
}

/// Appends a standalone varint-delimited message (used for top-level `MetricFamily` streams).
#[inline]
pub(super) fn delimited(buffer: &mut Vec<u8>, payload: &[u8]) {
    encode_varint(buffer, payload.len() as u64);
    buffer.extend_from_slice(payload);
}

/// Encodes a [`Duration`] as a `google.protobuf.Timestamp` submessage.
///
/// Uses proto3 presence semantics for `seconds` (field 1, `int64`) and `nanos` (field 2, `int32`),
/// omitting either field when its value is zero.
pub(super) fn timestamp(buffer: &mut Vec<u8>, tag: u32, duration: Duration) {
    let seconds = duration.as_secs() as i64;
    let nanos = duration.subsec_nanos() as i32;
    let len = if seconds != 0 { int64_len(1, seconds) } else { 0 }
        + if nanos != 0 { key_len(2) + varint_len(nanos as i64 as u64) } else { 0 };
    message_header(buffer, tag, len);
    if seconds != 0 {
        int64(buffer, 1, seconds);
    }
    if nanos != 0 {
        enumeration(buffer, 2, nanos);
    }
}

#[cfg(test)]
mod tests {
    use prost::encoding;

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
    fn scalar_primitives_match_prost_encoding() {
        let u64_cases = [
            0_u64,
            1,
            127,
            128,
            16_383,
            16_384,
            (1 << 21) - 1,
            1 << 21,
            (1 << 28) - 1,
            1 << 28,
            (1 << 35) - 1,
            1 << 35,
            (1 << 42) - 1,
            1 << 42,
            (1 << 49) - 1,
            1 << 49,
            (1 << 56) - 1,
            1 << 56,
            (1 << 63) - 1,
            1 << 63,
            u64::MAX,
        ];
        for tag in [1, 15, 16, 2047, 2048, (1 << 29) - 1] {
            for value in u64_cases {
                let mut expected = Vec::new();
                encoding::uint64::encode(tag, &value, &mut expected);
                let mut actual = Vec::new();
                uint64(&mut actual, tag, value);
                assert_eq!(actual, expected, "tag={tag} value={value}");
                assert_eq!(actual.len(), uint64_len(tag, value));
            }
            for value in [i64::MIN, -1, 0, 127, 128, 16_383, 16_384, i64::MAX] {
                let mut expected = Vec::new();
                encoding::int64::encode(tag, &value, &mut expected);
                let mut actual = Vec::new();
                int64(&mut actual, tag, value);
                assert_eq!(actual, expected, "tag={tag} value={value}");
                assert_eq!(actual.len(), int64_len(tag, value));
            }
            for value in [i32::MIN, -1, 0, 127, 128, 16_383, 16_384, i32::MAX] {
                let mut expected = Vec::new();
                encoding::int32::encode(tag, &value, &mut expected);
                let mut actual = Vec::new();
                enumeration(&mut actual, tag, value);
                assert_eq!(actual, expected, "tag={tag} value={value}");
            }
            for value in [0.0_f64, -0.0, 1.5, f64::INFINITY, f64::NEG_INFINITY] {
                let mut expected = Vec::new();
                encoding::double::encode(tag, &value, &mut expected);
                let mut actual = Vec::new();
                double(&mut actual, tag, value);
                assert_eq!(actual, expected, "tag={tag} value={value}");
                assert_eq!(actual.len(), double_len(tag));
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
