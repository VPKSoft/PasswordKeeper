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

//! Hides the exact length of the contents.
//!
//! Layout: length (4 bytes, big-endian), data, zeros. The total is rounded up to a multiple of 256
//! bytes, and for larger data to steps of at most a quarter of the size.

use crate::{Error, Result};
use zeroize::Zeroizing;

const LENGTH_LEN: usize = 4;
const MIN_STEP: usize = 256;

fn padded_len(len: usize) -> Option<usize> {
    let step = (len.checked_next_power_of_two()? / 8).max(MIN_STEP);
    len.checked_next_multiple_of(step)
}

pub(crate) fn pad(data: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    let len = u32::try_from(data.len()).map_err(|_| Error::InvalidFormat)?;
    let total = data
        .len()
        .checked_add(LENGTH_LEN)
        .and_then(padded_len)
        .ok_or(Error::InvalidFormat)?;
    // The full size is reserved first, so growing never leaves a copy of the data in memory
    let mut padded = Zeroizing::new(Vec::with_capacity(total));
    padded.extend_from_slice(&len.to_be_bytes());
    padded.extend_from_slice(data);
    padded.resize(total, 0);
    Ok(padded)
}

pub(crate) fn unpad(padded: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    let (len, rest) = padded
        .split_first_chunk::<LENGTH_LEN>()
        .ok_or(Error::InvalidFormat)?;
    let len = usize::try_from(u32::from_be_bytes(*len)).map_err(|_| Error::InvalidFormat)?;
    let (data, zeros) = rest.split_at_checked(len).ok_or(Error::InvalidFormat)?;
    if zeros.iter().any(|byte| *byte != 0) {
        return Err(Error::InvalidFormat);
    }
    Ok(Zeroizing::new(data.to_vec()))
}
