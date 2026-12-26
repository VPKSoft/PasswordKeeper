/*
MIT License

Copyright (c) 2026 Petteri Kautonen

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
*/

//! Reads the text of the files that other password managers export. The frontend finds out what is in them.

use serde::Serialize;
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
};
use zip::ZipArchive;

/// The most text that is read from a file, so that a small file can't be unpacked to fill the memory.
const MAX_TEXT_LEN: u64 = 64 * 1024 * 1024;

/// How the files that are ZIP archives begin.
const ZIP_START: [u8; 4] = *b"PK\x03\x04";

/// A text file, or one of those in an archive.
#[derive(Debug, PartialEq, Serialize)]
pub struct ExportedFile {
    name: String,
    text: String,
}

/// The result of reading a file.
#[derive(Serialize)]
pub struct ExportedFiles {
    files: Vec<ExportedFile>,
    /// A message if the file could not be read; otherwise empty.
    error: String,
}

/// Loads the file of another password manager.
///
/// # Arguments
/// * `file_name` - the file to load.
///
/// # Returns
/// The file, or those in it that can have entries. There are none if the archive has something else.
#[tauri::command(async)]
pub fn load_export_file(file_name: String) -> ExportedFiles {
    match read_files(&file_name, MAX_TEXT_LEN) {
        Ok(files) => ExportedFiles {
            files,
            error: String::new(),
        },
        Err(e) => ExportedFiles {
            files: Vec::new(),
            error: e.to_string(),
        },
    }
}

fn read_files(file_name: &str, max_len: u64) -> io::Result<Vec<ExportedFile>> {
    let mut file = File::open(file_name)?;
    let mut start = Vec::new();
    Read::by_ref(&mut file)
        .take(ZIP_START.len() as u64)
        .read_to_end(&mut start)?;
    file.seek(SeekFrom::Start(0))?;
    if start != ZIP_START {
        let text = read_text(file, max_len)?;
        return Ok(vec![ExportedFile {
            name: file_name.to_owned(),
            text,
        }]);
    }

    let mut archive = ZipArchive::new(file)?;
    let names: Vec<_> = archive
        .file_names()
        .filter_map(Result::ok)
        .map(|name| name.into_owned())
        .filter(|name| has_entries(name))
        .collect();
    let mut left = max_len;
    let mut files = Vec::new();
    for name in names {
        let text = read_text(archive.by_name(&name)?, left)?;
        left -= text.len() as u64;
        files.push(ExportedFile { name, text });
    }
    Ok(files)
}

/// Tells if a file in an archive can have entries. The others are mostly files that the user has attached to them, and
/// those can have any name inside their own folder.
fn has_entries(name: &str) -> bool {
    // 1Password, Bitwarden, Proton Pass and Dashlane
    matches!(name, "export.data" | "data.json" | "Proton Pass/data.json")
        || !name.contains(['/', '\\']) && name.to_lowercase().ends_with(".csv")
}

/// Reads UTF-8, or UTF-16 with a mark in the beginning.
fn read_text(source: impl Read, max_len: u64) -> io::Result<String> {
    let invalid = |message: &str| io::Error::new(io::ErrorKind::InvalidData, message);
    let mut bytes = Vec::new();
    source.take(max_len + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max_len {
        return Err(invalid("The file is too large."));
    }
    let to_utf16 = |rest: &[u8], to_unit: fn([u8; 2]) -> u16| {
        let units: Vec<_> = rest
            .chunks_exact(2)
            .map(|b| to_unit([b[0], b[1]]))
            .collect();
        String::from_utf16(&units).ok()
    };
    let text = match bytes.as_slice() {
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8(rest.to_vec()).ok(),
        [0xFF, 0xFE, rest @ ..] => to_utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => to_utf16(rest, u16::from_be_bytes),
        _ => String::from_utf8(bytes).ok(),
    };
    text.ok_or_else(|| invalid("The file is not a text file."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;
    use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

    fn read(bytes: &[u8], max_len: u64) -> io::Result<Vec<ExportedFile>> {
        let mut file = NamedTempFile::new()?;
        file.write_all(bytes)?;
        read_files(file.path().to_str().unwrap(), max_len)
    }

    fn archive(files: &[(&str, &str)], method: CompressionMethod) -> Vec<u8> {
        let mut bytes = io::Cursor::new(Vec::new());
        let mut writer = ZipWriter::new(&mut bytes);
        let options = SimpleFileOptions::default().compression_method(method);
        for (name, text) in files {
            writer.start_file(*name, options).unwrap();
            writer.write_all(text.as_bytes()).unwrap();
        }
        writer.finish().unwrap();
        bytes.into_inner()
    }

    #[test]
    fn a_text_is_read_in_any_usual_encoding() {
        let utf16 = |to_bytes: fn(u16) -> [u8; 2]| -> Vec<u8> {
            "\u{feff}ä🔑".encode_utf16().flat_map(to_bytes).collect()
        };
        for bytes in [
            "ä🔑".as_bytes().to_vec(),
            "\u{feff}ä🔑".as_bytes().to_vec(),
            utf16(u16::to_le_bytes),
            utf16(u16::to_be_bytes),
        ] {
            assert_eq!(read(&bytes, 100).unwrap()[0].text, "ä🔑");
        }
        assert!(read(&[b'a', 0xE4, b'b'], 100).is_err());
    }

    #[test]
    fn only_the_files_with_entries_are_read_from_an_archive() {
        let files = [
            ("export.data", "1"),
            ("data.json", "2"),
            ("Proton Pass/data.json", "3"),
            ("credentials.csv", "4"),
            ("export.attributes", "no"),
            ("files/attached.csv", "no"),
            ("Proton Pass/files/data.json", "no"),
            ("attachments/id/data.json", "no"),
        ];
        for method in [CompressionMethod::Stored, CompressionMethod::Deflated] {
            let mut texts: Vec<_> = read(&archive(&files, method), 100)
                .unwrap()
                .into_iter()
                .map(|file| file.text)
                .collect();
            texts.sort();
            assert_eq!(texts, ["1", "2", "3", "4"]);
        }
    }

    #[test]
    fn too_much_text_is_not_unpacked() {
        let half = "a".repeat(60);
        let files = [("a.csv", half.as_str()), ("b.csv", half.as_str())];
        let bytes = archive(&files, CompressionMethod::Deflated);
        assert!(read(&bytes, 120).is_ok());
        assert!(read(&bytes, 119).is_err());
        assert!(read(half.as_bytes(), 59).is_err());
    }
}
