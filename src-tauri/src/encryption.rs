/*
MIT License

Copyright (c) 2023 Petteri Kautonen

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

use aes_gcm_siv::{
    aead::{generic_array::GenericArray, Aead, KeyInit},
    Aes256GcmSiv,
};
use anyhow::anyhow;
use rand::{rng, RngCore};
use std::str;
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::Path,
};
use tempfile::NamedTempFile;
use zeroize::Zeroize;

// Based on a code by Sylvain Kerkour: https://github.com/skerkour/kerkour.com/tree/main/blog/2021/rust_file_encryption
// Based on a code by Sylvain Kerkour: https://github.com/skerkour/kerkour.com/tree/main/blog/2022/rust_file_encryption_with_password

/// Encrypts a specified file content string to a specified file name with specified password.
/// # Arguments
///
/// * `file_name` - the file name to save the data in encrypted form.
/// * `password` - the password to use for encryption.
/// * `content` - the contents to save into the file in encrypted form.
///
/// # Remarks
/// * The data is encrypted using [Aes256GcmSiv](https://en.wikipedia.org/wiki/AES-GCM-SIV) algorithm with [Argon2](https://en.wikipedia.org/wiki/Argon2) / Argon2id key derivation function.
/// * If the file already exists it is overridden.
pub fn encrypt_small_file(
    file_path: &str,
    password: &str,
    content: &str,
) -> Result<(), anyhow::Error> {
    let argon2_config = argon2_config();

    let mut salt = [0u8; 32];
    let mut nonce = [0u8; 12];

    let mut rng = rng();
    rng.fill_bytes(&mut salt);
    rng.fill_bytes(&mut nonce);

    let mut key = argon2::hash_raw(password.as_bytes(), &salt, &argon2_config)?;

    let pass = GenericArray::clone_from_slice(&key[..32]);

    let cipher = Aes256GcmSiv::new(&pass);

    let encrypted_file = cipher
        .encrypt(nonce.as_ref().into(), content.as_bytes())
        .map_err(|err| anyhow!("Encrypting small file: {}", err))?;
    let len: u64 = encrypted_file.len().try_into().unwrap();

    let mut data = Vec::with_capacity(salt.len() + nonce.len() + 8 + encrypted_file.len());
    data.extend_from_slice(&salt);
    data.extend_from_slice(&nonce);
    data.extend_from_slice(&len.to_le_bytes());
    data.extend_from_slice(&encrypted_file);
    replace_file(Path::new(file_path), &data)?;

    salt.zeroize();
    nonce.zeroize();
    key.zeroize();

    Ok(())
}

/// Writes a file so that an existing one stays as it was if anything goes wrong, e.g. the disk is full.
///
/// The data is first written to a temporary file in the same folder, which then replaces the file.
/// # Arguments
///
/// * `file_path` - the file to create or replace.
/// * `data` - the new contents of the file.
fn replace_file(file_path: &Path, data: &[u8]) -> io::Result<()> {
    // If the file is a link, replace the file it leads to and not the link
    let file_path = fs::canonicalize(file_path).unwrap_or_else(|_| file_path.to_path_buf());
    let permissions = match fs::metadata(&file_path) {
        Ok(metadata) if metadata.permissions().readonly() => {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(metadata) => Some(metadata.permissions()),
        Err(_) => None,
    };
    let folder = match file_path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };

    let mut file = match NamedTempFile::new_in(folder) {
        Ok(file) => file,
        // The file may be writable even if no new files can be created in the folder
        Err(_) if permissions.is_some() => {
            let mut file = File::create(&file_path)?;
            file.write_all(data)?;
            return file.sync_all();
        }
        Err(error) => return Err(error),
    };
    file.write_all(data)?;
    if let Some(permissions) = permissions {
        file.as_file().set_permissions(permissions)?;
    }
    // Make sure that the data is on the disk before the old file is replaced
    file.as_file().sync_all()?;
    file.persist(&file_path)?;
    Ok(())
}

/// Decrypts a specified file content to a string using the specified password.
/// # Arguments
///
/// * `file_name` - the file to decrypt the data from.
/// * `password` - the password to use for encryption.
///
/// # Returns
/// A string with the file contents decrypted or an error.
///
/// # Remarks
/// * The data is decrypted using [Aes256GcmSiv](https://en.wikipedia.org/wiki/AES-GCM-SIV) algorithm with [Argon2](https://en.wikipedia.org/wiki/Argon2) / Argon2id key derivation function.
pub fn decrypt_small_file(file_path: &str, password: &str) -> Result<String, anyhow::Error> {
    let mut salt = [0u8; 32];
    let mut nonce = [0u8; 12];
    let mut size_data = [0u8; 8];

    let mut file = File::open(file_path)?;

    file.read_exact(&mut salt)
        .map_err(|err| anyhow!("Error reading salt: {}", err))?;
    file.read_exact(&mut nonce)
        .map_err(|err| anyhow!("Error reading nonce: {}", err))?;
    file.read_exact(&mut size_data)
        .map_err(|err| anyhow!("Error reading saved data size: {}", err))?;

    // The size may be wrong in a damaged file, so it is not used for reserving memory
    let len = u64::from_le_bytes(size_data);
    let mut data_buff = Vec::new();
    file.take(len).read_to_end(&mut data_buff)?;
    if data_buff.len() as u64 != len {
        return Err(anyhow!("The file is not complete."));
    }

    let argon2_config = argon2_config();

    let mut key = argon2::hash_raw(password.as_bytes(), &salt, &argon2_config)?;

    let pass = GenericArray::clone_from_slice(&key[..32]);

    let cipher = Aes256GcmSiv::new(&pass);

    let decrypted_data = cipher
        .decrypt(nonce.as_ref().into(), data_buff.as_slice())
        .map_err(|err| anyhow!("Decrypting small file: {}", err))?;

    let result = str::from_utf8(&decrypted_data)?;

    salt.zeroize();
    nonce.zeroize();
    key.zeroize();

    Ok(result.to_string())
}

/// Creates an [Argon2](https://en.wikipedia.org/wiki/Argon2) / Argon2id key derivation function configuration.
/// # Returns
/// An [Argon2](https://en.wikipedia.org/wiki/Argon2) / Argon2id key derivation function configuration.
fn argon2_config<'a>() -> argon2::Config<'a> {
    return argon2::Config {
        variant: argon2::Variant::Argon2id,
        hash_length: 32,
        lanes: 8,
        mem_cost: 16 * 1024,
        time_cost: 8,
        ..Default::default()
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    const PASSWORD: &str = "test password ä";
    const CONTENT: &str = r#"{"text":"Hyvää päivää"}"#;

    /// Creates a folder and a path in it for a file.
    fn new_path() -> (TempDir, String) {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("test.pkd");
        let path = path.to_str().unwrap().to_owned();
        (folder, path)
    }

    fn count_files(folder: &TempDir) -> usize {
        fs::read_dir(folder.path()).unwrap().count()
    }

    #[test]
    fn opens_a_file_saved_by_an_earlier_version() {
        // Saved by version 0.9.2. Don't create it again, as the users have files like this
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/test_data/current_format.pkd");
        assert_eq!(decrypt_small_file(path, PASSWORD).unwrap(), CONTENT);
    }

    #[test]
    fn saves_a_new_file_and_replaces_it() {
        let (folder, path) = new_path();
        let long = CONTENT.repeat(100_000);
        for content in [CONTENT, long.as_str(), ""] {
            encrypt_small_file(&path, PASSWORD, content).unwrap();
            assert_eq!(decrypt_small_file(&path, PASSWORD).unwrap(), content);
            // The size of the salt, the nonce, the length and the tag
            let size = fs::metadata(&path).unwrap().len();
            assert_eq!(size, (32 + 12 + 8 + content.len() + 16) as u64);
        }
        assert_eq!(count_files(&folder), 1, "no temporary files are left");
    }

    #[test]
    fn refuses_a_wrong_password_and_damaged_files() {
        let (_folder, path) = new_path();
        encrypt_small_file(&path, PASSWORD, CONTENT).unwrap();
        assert!(decrypt_small_file(&path, "wrong").is_err());

        let data = fs::read(&path).unwrap();
        for len in [0, 31, 40, 50, 52, data.len() - 1] {
            fs::write(&path, &data[..len]).unwrap();
            assert!(decrypt_small_file(&path, PASSWORD).is_err(), "{len}");
        }

        // A huge length doesn't make the app run out of memory
        let mut damaged = data.clone();
        damaged[44..52].copy_from_slice(&u64::MAX.to_le_bytes());
        fs::write(&path, damaged).unwrap();
        let error = decrypt_small_file(&path, PASSWORD).unwrap_err();
        assert_eq!(error.to_string(), "The file is not complete.");
    }

    #[test]
    fn a_failed_save_keeps_the_old_file() {
        let (folder, path) = new_path();
        encrypt_small_file(&path, PASSWORD, CONTENT).unwrap();
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&path, permissions.clone()).unwrap();

        assert!(encrypt_small_file(&path, PASSWORD, "new").is_err());
        assert_eq!(decrypt_small_file(&path, PASSWORD).unwrap(), CONTENT);
        assert_eq!(count_files(&folder), 1);

        // Windows can't delete a read-only file with the folder
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        fs::set_permissions(&path, permissions).unwrap();
    }

    #[test]
    fn an_unknown_folder_is_an_error() {
        let (folder, _) = new_path();
        let path = folder.path().join("missing").join("test.pkd");
        assert!(encrypt_small_file(path.to_str().unwrap(), PASSWORD, CONTENT).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn keeps_links_and_permissions() {
        use std::os::unix::fs::{symlink, PermissionsExt};

        let (folder, path) = new_path();
        encrypt_small_file(&path, PASSWORD, CONTENT).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        let link = folder.path().join("link.pkd");
        symlink(&path, &link).unwrap();

        encrypt_small_file(link.to_str().unwrap(), PASSWORD, "new").unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(decrypt_small_file(&path, PASSWORD).unwrap(), "new");
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o640);
    }
}
