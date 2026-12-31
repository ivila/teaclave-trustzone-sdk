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

//! Safe wrappers for the GlobalPlatform TEE BigInt arithmetic API.
//!
//! [`BigInt`] owns a fixed-capacity TEE integer buffer. Conversions are named
//! `from_*` / `to_*`, with `try_from_*` / `try_to_*` when fallible. Arithmetic
//! operations are inherent methods on [`BigInt`]. Methods that can return an
//! error use a `try_*` name and return [`crate::Result`]. GP-defined panic
//! preconditions are passed to the TEE without pre-checking.

mod bigint;
mod convert;
mod fmm;
mod ops;

pub use bigint::Sign;
pub use fmm::{BigIntFmm, BigIntFmmContext};

use alloc::vec::Vec;

use crate::{ErrorKind, Result, raw, tee_check};

const BITS_PER_WORD: u32 = u32::BITS;

/// A signed arbitrary-precision integer backed by the TEE arithmetic API.
pub struct BigInt {
    storage: Vec<raw::TEE_BigInt>,
}

impl BigInt {
    fn capacity_bits(&self) -> u32 {
        let words = self.storage.len() - raw::BIGINT_HDR_SIZE_IN_U32;
        let bits = words * BITS_PER_WORD as usize;
        u32::try_from(bits).expect("BigInt capacity must fit in u32")
    }

    /// Allocates a zero BigInt backed by `len` raw TEE words.
    ///
    /// This is the O(1) capacity path: callers that only need a result at least
    /// as large as an existing operand can reuse its `storage.len()` or
    /// `capacity_bits()` without calling `bit_len()`, which triggers an
    /// expensive `TEE_BigIntGetBitCount` query through the TEE arithmetic API.
    fn allocate_words(len: usize) -> Self {
        let mut storage = alloc::vec![0; len];
        // SAFETY: `storage` is a writable buffer of `len` u32 words.
        unsafe { raw::TEE_BigIntInit(storage.as_mut_ptr(), len) };
        Self { storage }
    }

    fn allocate(bits: u32) -> Self {
        Self::allocate_words(storage_len_for_bits(bits))
    }

    fn try_allocate_words(len: usize) -> Result<Self> {
        let mut storage = try_allocate_zeroed::<raw::TEE_BigInt>(len)?;
        // SAFETY: `storage` is a writable buffer of `len` u32 words.
        unsafe { raw::TEE_BigIntInit(storage.as_mut_ptr(), len) };
        Ok(Self { storage })
    }

    fn try_exp_mod_with_context(
        &self,
        exponent: &BigInt,
        modulus: &BigInt,
        context: *const raw::TEE_BigIntFMMContext,
    ) -> Result<BigInt> {
        let mut result = Self::try_allocate_words(modulus.storage.len())?;
        // SAFETY: all pointers refer to initialized TEE BigInt buffers. Operand
        // constraints and panic behavior follow the GP contract of TEE_BigIntExpMod.
        tee_check(unsafe {
            raw::TEE_BigIntExpMod(
                result.storage.as_mut_ptr(),
                self.storage.as_ptr(),
                exponent.storage.as_ptr(),
                modulus.storage.as_ptr(),
                context,
            )
        })?;
        Ok(result)
    }
}

fn storage_len_for_words(data_words: usize) -> usize {
    data_words + raw::BIGINT_HDR_SIZE_IN_U32
}

fn storage_len_for_bits(bits: u32) -> usize {
    storage_len_for_words(bits.div_ceil(BITS_PER_WORD) as usize)
}

fn try_allocate_zeroed<T: Default>(len: usize) -> Result<Vec<T>> {
    let mut storage = Vec::new();
    storage
        .try_reserve_exact(len)
        .map_err(|_| ErrorKind::OutOfMemory)?;
    storage.resize_with(len, T::default);
    Ok(storage)
}
