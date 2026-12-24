//! Writing a finished backup folder as one zip.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use atlas_core::folders::write_then_place_as;
use atlas_core::{Error, Result};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::refuse_too_many_entries;

fn failed(_: zip::result::ZipError) -> Error {
    Error::Rejected("the zip file could not be written".into())
}

/// Every plain file under `folder`, as `/`-separated names below it.
fn files_below(folder: &Path, below: &str, out: &mut Vec<String>) -> Result<()> {
    for entry in fs::read_dir(folder.join(below))? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| Error::Rejected("the folder path is not valid text".into()))?;
        let path = if below.is_empty() {
            name
        } else {
            format!("{below}/{name}")
        };
        if kind.is_dir() {
            files_below(folder, &path, out)?;
        } else if kind.is_file() {
            out.push(path);
        }
    }
    Ok(())
}

/// Writes `folder`, a finished backup, as `<name>.zip` in `parent` (`-2`, `-3`... when taken),
/// reads it all back, and only then gives it that name. Nothing is ever replaced.
///
/// Until then it is `<name>.zip-unfinished`: a crash leaves a file the user can see, which like an
/// unfinished backup folder is never removed by the app, as it can hold a full copy of the data.
pub fn pack(folder: &Path, name: &str, parent: &Path) -> Result<PathBuf> {
    let free = |path: &Path| path.symlink_metadata().is_err();
    let (target, temporary) = (1..100)
        .map(|n| {
            let stem = match n {
                1 => name.to_string(),
                n => format!("{name}-{n}"),
            };
            (
                parent.join(format!("{stem}.zip")),
                parent.join(format!("{stem}.zip-unfinished")),
            )
        })
        .find(|(target, temporary)| free(target) && free(temporary))
        .ok_or_else(|| Error::Rejected("there are too many backups with this name there".into()))?;
    let mut files = Vec::new();
    files_below(folder, "", &mut files)?;
    files.sort();
    write_then_place_as(&temporary, &target, |temporary, file| {
        let mut zip = ZipWriter::new(file);
        // Zip64 for every entry, or one over 4 GiB fails half way.
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .large_file(true);
        let mut sizes = Vec::with_capacity(files.len());
        for path in &files {
            zip.start_file(format!("{name}/{path}"), options)
                .map_err(failed)?;
            sizes.push(io::copy(&mut File::open(folder.join(path))?, &mut zip)?);
        }
        zip.finish().map_err(failed)?.sync_all()?;
        verify(temporary, &sizes)
    })?;
    Ok(target)
}

/// Reads every entry to its end, which checks its checksum, and compares its size.
fn verify(zip: &Path, sizes: &[u64]) -> Result<()> {
    let bad = || Error::Rejected("the zip file did not pass its check".into());
    // The check unpacking runs first, so that nothing is written that it would refuse.
    let mut file = File::open(zip)?;
    refuse_too_many_entries(&mut file, sizes.len()).map_err(|_| bad())?;
    let mut archive = ZipArchive::new(file).map_err(|_| bad())?;
    if archive.len() != sizes.len() {
        return Err(bad());
    }
    for (index, size) in sizes.iter().enumerate() {
        let mut entry = archive.by_index(index).map_err(|_| bad())?;
        if io::copy(&mut entry, &mut io::sink()).map_err(|_| bad())? != *size {
            return Err(bad());
        }
    }
    Ok(())
}
