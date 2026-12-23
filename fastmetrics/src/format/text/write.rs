use std::{fmt, time::Duration};

use super::config::TimestampFormat;
use crate::error::Result;

#[inline]
pub(super) fn i64(writer: &mut impl fmt::Write, value: i64) -> Result<()> {
    writer.write_str(itoa::Buffer::new().format(value))?;
    Ok(())
}

#[inline]
pub(super) fn u64(writer: &mut impl fmt::Write, value: u64) -> Result<()> {
    writer.write_str(itoa::Buffer::new().format(value))?;
    Ok(())
}

#[inline]
pub(super) fn f32(writer: &mut impl fmt::Write, value: f32) -> Result<()> {
    if value.is_finite() {
        writer.write_str(zmij::Buffer::new().format_finite(value))?;
    } else if value.is_nan() {
        writer.write_str("NaN")?;
    } else if value.is_sign_positive() {
        writer.write_str("+Inf")?;
    } else {
        writer.write_str("-Inf")?;
    }
    Ok(())
}

#[inline]
pub(super) fn f64(writer: &mut impl fmt::Write, value: f64) -> Result<()> {
    if value.is_finite() {
        writer.write_str(zmij::Buffer::new().format_finite(value))?;
    } else if value.is_nan() {
        writer.write_str("NaN")?;
    } else if value.is_sign_positive() {
        writer.write_str("+Inf")?;
    } else {
        writer.write_str("-Inf")?;
    }
    Ok(())
}

pub(super) fn timestamp(
    writer: &mut impl fmt::Write,
    duration: Duration,
    format: TimestampFormat,
) -> Result<()> {
    match format {
        TimestampFormat::Seconds => {
            writer.write_str(itoa::Buffer::new().format(duration.as_secs()))?;
            let nanos = duration.subsec_nanos();
            if nanos != 0 {
                let mut frac = itoa::Buffer::new();
                let digits = frac.format(nanos);
                writer.write_str(".")?;
                writer.write_str(&"000000000"[digits.len()..])?;
                writer.write_str(digits.trim_end_matches('0'))?;
            }
        },
        TimestampFormat::Milliseconds => {
            let millis = duration.as_millis();
            let millis = if millis > i64::MAX as u128 { i64::MAX } else { millis as i64 };
            writer.write_str(itoa::Buffer::new().format(millis))?;
        },
    }
    Ok(())
}

pub(super) fn escaped_help(writer: &mut impl fmt::Write, mut help: &str) -> Result<()> {
    while let Some(idx) = help.find(['\\', '\n', '"']) {
        let (head, tail) = help.split_at(idx);
        writer.write_str(head)?;
        let (escaped, advance) =
            if tail.starts_with("\\\\") || tail.starts_with("\\\"") || tail.starts_with("\\n") {
                (&tail[..2], 2)
            } else {
                match tail.chars().next() {
                    Some('\\') => ("\\\\", 1),
                    Some('\n') => ("\\n", 1),
                    Some('"') => ("\\\"", 1),
                    _ => unreachable!(),
                }
            };
        writer.write_str(escaped)?;
        help = &tail[advance..];
    }
    writer.write_str(help)?;
    Ok(())
}

pub(super) fn escaped_quoted(writer: &mut impl fmt::Write, mut value: &str) -> Result<()> {
    while let Some(idx) = value.find(['\\', '\n', '"']) {
        let (head, tail) = value.split_at(idx);
        writer.write_str(head)?;
        let escaped = match tail.chars().next() {
            Some('\\') => "\\\\",
            Some('\n') => "\\n",
            Some('"') => "\\\"",
            _ => unreachable!(),
        };
        writer.write_str(escaped)?;
        value = &tail[1..];
    }
    writer.write_str(value)?;
    Ok(())
}
