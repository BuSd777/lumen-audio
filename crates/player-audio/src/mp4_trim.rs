//! Minimal bounded ISO BMFF edit-list reader. Symphonia 0.6.1 parses ELST but
//! does not yet apply it to AAC packets. Only one unit-rate media edit is accepted.
use anyhow::{Context, Result, ensure};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};
#[derive(Clone, Copy, Debug)]
pub struct Trim {
    pub skip: u64,
    pub frames: u64,
}
#[derive(Clone, Copy)]
struct Atom {
    kind: [u8; 4],
    start: u64,
    end: u64,
}
fn atoms(file: &mut File, start: u64, end: u64) -> Result<Vec<Atom>> {
    let mut at = start;
    let mut result = vec![];
    while at + 8 <= end {
        ensure!(result.len() < 100_000, "Too many MP4 atoms");
        file.seek(SeekFrom::Start(at))?;
        let mut h = [0; 8];
        file.read_exact(&mut h)?;
        let mut size = u32::from_be_bytes(h[..4].try_into()?) as u64;
        let mut header = 8;
        if size == 1 {
            let mut extended = [0; 8];
            file.read_exact(&mut extended)?;
            size = u64::from_be_bytes(extended);
            header = 16;
        } else if size == 0 {
            size = end - at;
        }
        ensure!(size >= header && size <= end - at, "Invalid MP4 atom size");
        result.push(Atom {
            kind: h[4..].try_into()?,
            start: at + header,
            end: at + size,
        });
        at += size;
    }
    Ok(result)
}
fn payload(file: &mut File, atom: Atom, needed: usize) -> Result<Vec<u8>> {
    ensure!(
        atom.end - atom.start >= needed as u64,
        "Truncated MP4 metadata"
    );
    file.seek(SeekFrom::Start(atom.start))?;
    let mut bytes = vec![0; needed];
    file.read_exact(&mut bytes)?;
    Ok(bytes)
}
fn u32at(bytes: &[u8], offset: usize) -> Result<u32> {
    Ok(u32::from_be_bytes(
        bytes
            .get(offset..offset + 4)
            .context("MP4 field out of bounds")?
            .try_into()?,
    ))
}
fn full_offset(bytes: &[u8]) -> Result<usize> {
    match bytes[0] {
        0 => Ok(12),
        1 => Ok(20),
        _ => anyhow::bail!("Unsupported MP4 metadata version"),
    }
}
pub fn read(path: &Path, track_id: u32, sample_rate: u32) -> Result<Option<Trim>> {
    let mut file = File::open(path)?;
    let end = file.metadata()?.len();
    let top = atoms(&mut file, 0, end)?;
    let Some(moov) = top.into_iter().find(|a| a.kind == *b"moov") else {
        return Ok(None);
    };
    let children = atoms(&mut file, moov.start, moov.end)?;
    let mvhd = *children
        .iter()
        .find(|a| a.kind == *b"mvhd")
        .context("Missing MP4 movie header")?;
    let data = payload(&mut file, mvhd, 24)?;
    let movie_scale = u32at(&data, full_offset(&data)?)?;
    ensure!(movie_scale > 0, "Invalid movie timebase");
    for trak in children.into_iter().filter(|a| a.kind == *b"trak") {
        let children = atoms(&mut file, trak.start, trak.end)?;
        let Some(tkhd) = children.iter().find(|a| a.kind == *b"tkhd") else {
            continue;
        };
        let data = payload(&mut file, *tkhd, 24)?;
        if u32at(&data, full_offset(&data)?)? != track_id {
            continue;
        }
        let Some(edts) = children.iter().find(|a| a.kind == *b"edts") else {
            return Ok(None);
        };
        let edits = atoms(&mut file, edts.start, edts.end)?;
        let Some(elst) = edits.into_iter().find(|a| a.kind == *b"elst") else {
            return Ok(None);
        };
        let data = payload(&mut file, elst, 8)?;
        let count = u32at(&data, 4)?;
        ensure!(
            count == 1,
            "Multiple/empty MP4 edits require a full edit timeline"
        );
        let width = if data[0] == 1 {
            20
        } else {
            ensure!(data[0] == 0, "Unsupported ELST version");
            12
        };
        let data = payload(&mut file, elst, 8 + width)?;
        let (duration, media_time, rate_offset) = if width == 20 {
            (
                u64::from_be_bytes(data[8..16].try_into()?),
                i64::from_be_bytes(data[16..24].try_into()?),
                24,
            )
        } else {
            (
                u32at(&data, 8)? as u64,
                i32::from_be_bytes(data[12..16].try_into()?) as i64,
                16,
            )
        };
        ensure!(
            media_time >= 0 && data[rate_offset..rate_offset + 4] == [0, 1, 0, 0],
            "Non-unit or empty MP4 edit is unsupported"
        );
        let mdia = *children
            .iter()
            .find(|a| a.kind == *b"mdia")
            .context("Missing MDIA")?;
        let media_atoms = atoms(&mut file, mdia.start, mdia.end)?;
        let mdhd = media_atoms
            .into_iter()
            .find(|a| a.kind == *b"mdhd")
            .context("Missing MDHD")?;
        let data = payload(&mut file, mdhd, 24)?;
        let media_scale = u32at(&data, full_offset(&data)?)?;
        ensure!(media_scale > 0, "Invalid media timebase");
        let skip = ((media_time as u128 * sample_rate as u128 + media_scale as u128 / 2)
            / media_scale as u128)
            .try_into()?;
        let frames = ((duration as u128 * sample_rate as u128 + movie_scale as u128 / 2)
            / movie_scale as u128)
            .try_into()?;
        return Ok(Some(Trim { skip, frames }));
    }
    Ok(None)
}
