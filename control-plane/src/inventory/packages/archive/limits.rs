//! Archive limits: the download and unpack budget, the raw tar pass that counts what tar would
//! skip or read into memory, and the stop flag of an attempt that is gone.

use std::{
    fs::File,
    sync::atomic::{AtomicBool, Ordering},
};

use super::unreadable;

/// The most an archive may download as and unpack to, in bytes and in entries.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub download: u64,
    pub unpacked: u64,
    pub entries: usize,
}

impl Limits {
    pub const PRODUCTION: Self = Self {
        download: 1 << 30,
        unpacked: 4 << 30,
        entries: 200_000,
    };
}

/// The largest tar extension entry (GNU long name or link, pax header): tar reads it whole.
const MAX_EXTENSION: u64 = 64 << 10;

/// A raw pass over a tar.gz before anything is written: tar reads an extension entry whole into
/// memory, and entries it skips inflate too, so every declared size and entry counts.
pub(super) fn declared(file: File, limits: &Limits, stop: &AtomicBool) -> Result<(), String> {
    let mut tar = tar::Archive::new(flate2::read::MultiGzDecoder::new(file));
    let entries = tar.entries().map_err(unreadable)?.raw(true);
    let (mut count, mut bytes) = (0_usize, 0_u64);
    for entry in entries {
        stopped(stop)?;
        let entry = entry.map_err(unreadable)?;
        let header = entry.header();
        let kind = header.entry_type();
        let size = header.size().map_err(unreadable)?;
        let extension = kind.is_gnu_longname()
            || kind.is_gnu_longlink()
            || kind.is_pax_local_extensions()
            || kind.is_pax_global_extensions();
        if extension && size > MAX_EXTENSION {
            return Err(format!(
                "the archive has an extension entry larger than {} KiB",
                MAX_EXTENSION >> 10
            ));
        }
        count += 1;
        bytes = bytes.saturating_add(size);
        if count > limits.entries {
            return Err(too_many(limits));
        }
        if bytes > limits.unpacked {
            return Err(too_large(limits));
        }
    }
    Ok(())
}

pub(super) struct Budget<'a> {
    pub(super) limits: &'a Limits,
    stop: &'a AtomicBool,
    entries: usize,
    pub(super) bytes: u64,
}

impl<'a> Budget<'a> {
    pub(super) fn new(limits: &'a Limits, stop: &'a AtomicBool) -> Self {
        Self {
            limits,
            stop,
            entries: 0,
            bytes: 0,
        }
    }

    pub(super) fn entry(&mut self) -> Result<(), String> {
        stopped(self.stop)?;
        self.entries += 1;
        if self.entries > self.limits.entries {
            return Err(too_many(self.limits));
        }
        Ok(())
    }
}

fn stopped(stop: &AtomicBool) -> Result<(), String> {
    if stop.load(Ordering::Relaxed) {
        return Err("unpacking was stopped".to_owned());
    }
    Ok(())
}

pub(super) fn too_many(limits: &Limits) -> String {
    format!("the archive has more than {} entries", limits.entries)
}

pub(super) fn too_large(limits: &Limits) -> String {
    format!(
        "the archive unpacks to more than {}",
        bytes(limits.unpacked)
    )
}

/// A size in GiB when it is whole GiB, else in bytes.
pub fn bytes(size: u64) -> String {
    if size >= 1 << 30 && size.is_multiple_of(1 << 30) {
        format!("{} GiB", size >> 30)
    } else {
        format!("{size} bytes")
    }
}
