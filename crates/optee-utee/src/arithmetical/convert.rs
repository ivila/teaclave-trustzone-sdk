// Licensed to the Apache Software Foundation (ASF) under one
// or more contributor license agreements.  See the NOTICE file
// distributed with this work for additional information
// regarding copyright ownership.  The ASF licenses this file
// to you under the Apache License, Version 2.0 (the
// "License"); you may not use this file except in compliance
// with the License.  You may obtain a copy of the License at
//
//   http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing,
// software distributed under the License is distributed on an
// "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
// KIND, either express or implied.  See the License for the
// specific language governing permissions and limitations
// under the License.

use alloc::vec::Vec;
use core::fmt;

use super::{BigInt, Sign, storage_len_for_words, try_allocate_zeroed};
use crate::{Result, raw, tee_check};

const BYTES_PER_WORD: usize = core::mem::size_of::<raw::TEE_BigInt>();

impl BigInt {
    fn try_from_octet_string(bytes: &[u8], sign: Sign) -> Result<Self> {
        let len = storage_len_for_words(bytes.len().div_ceil(BYTES_PER_WORD));
        let mut result = Self::try_allocate_words(len)?;
        // SAFETY: both buffers are valid for the supplied lengths and `result`
        // has enough capacity for all bits of `bytes`.
        tee_check(unsafe {
            raw::TEE_BigIntConvertFromOctetString(
                result.storage.as_mut_ptr(),
                bytes.as_ptr(),
                bytes.len(),
                i32::from(sign),
            )
        })?;
        Ok(result)
    }

    /// Converts a signed 32-bit integer into a `BigInt`.
    pub fn from_i32(value: i32) -> Self {
        let mut result = BigInt::allocate(i32::BITS);
        // SAFETY: `result` has capacity for any `i32` value.
        unsafe { raw::TEE_BigIntConvertFromS32(result.storage.as_mut_ptr(), value) };
        result
    }

    /// Creates a `BigInt` from a non-negative big-endian magnitude.
    ///
    /// # Errors
    ///
    /// Returns `OutOfMemory` if the backing storage cannot be allocated, or a
    /// TEE conversion error.
    pub fn try_from_be_bytes(bytes: &[u8]) -> Result<Self> {
        Self::try_from_octet_string(bytes, Sign::Positive)
    }

    /// Creates a `BigInt` from a signed big-endian magnitude.
    ///
    /// # Errors
    ///
    /// Returns `OutOfMemory` if the backing storage cannot be allocated, or a
    /// TEE conversion error.
    pub fn try_from_signed_be_bytes(bytes: &[u8], sign: Sign) -> Result<Self> {
        Self::try_from_octet_string(bytes, sign)
    }

    /// Returns the magnitude as a big-endian octet string.
    ///
    /// The value zero is encoded as an empty vector. The encoded bytes contain
    /// only the magnitude; the sign is returned separately by
    /// [`BigInt::try_to_signed_be_bytes`].
    ///
    /// # Errors
    ///
    /// Returns `OutOfMemory` if the output buffer cannot be allocated, or
    /// propagates any error reported by `TEE_BigIntConvertToOctetString`.
    pub fn try_to_be_bytes(&self) -> Result<Vec<u8>> {
        // Use the full allocated TEE_BigInt storage as a conservative output
        // bound. This avoids TEE_BigIntGetBitCount and makes no assumption about
        // how many words the implementation reserves for its header.
        let len = self.storage.len() * BYTES_PER_WORD;
        let mut buffer = try_allocate_zeroed::<u8>(len)?;
        let mut out_len = len;
        // SAFETY: `buffer` is writable for `out_len` bytes, `self` is an
        // initialized TEE bigint, and the TEE_BigInt representation fits within
        // its allocated storage.
        tee_check(unsafe {
            raw::TEE_BigIntConvertToOctetString(
                buffer.as_mut_ptr(),
                &mut out_len,
                self.storage.as_ptr(),
            )
        })?;
        buffer.truncate(out_len);
        Ok(buffer)
    }

    /// Returns the sign and magnitude as a big-endian octet string.
    ///
    /// # Errors
    ///
    /// Returns `OutOfMemory` if the output buffer cannot be allocated, or
    /// propagates any error reported by `TEE_BigIntConvertToOctetString`.
    pub fn try_to_signed_be_bytes(&self) -> Result<(Sign, Vec<u8>)> {
        Ok((self.sign(), self.try_to_be_bytes()?))
    }

    /// Converts the signed value to an `i32` if it fits.
    ///
    /// # Errors
    ///
    /// Returns `Overflow` if the value does not fit in an `i32`.
    pub fn try_to_i32(&self) -> Result<i32> {
        let mut value = 0;
        // SAFETY: `value` is writable and `self` is initialized.
        tee_check(unsafe { raw::TEE_BigIntConvertToS32(&mut value, self.storage.as_ptr()) })?;
        Ok(value)
    }
}

impl fmt::Debug for BigInt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (sign, bytes) = self.try_to_signed_be_bytes().map_err(|_| fmt::Error)?;
        let sign = if sign == Sign::Negative { "-" } else { "" };
        match bytes.len() {
            0 => write!(f, "{sign}0x0"),
            _ => write!(f, "{sign}0x{}", hex::encode(&bytes)),
        }
    }
}
