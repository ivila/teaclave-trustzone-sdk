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

use super::{BigInt, try_allocate_zeroed};
use crate::{ErrorKind, Result, raw, tee_check};

/// Context for fast modular multiplication modulo a borrowed modulus.
pub struct BigIntFmmContext<'m> {
    modulus: &'m BigInt,
    storage: Vec<raw::TEE_BigIntFMMContext>,
    // Cached TEE_BigIntFMMSizeInU32 result for the borrowed modulus.
    fmm_len: usize,
}

impl<'m> BigIntFmmContext<'m> {
    /// Creates a reusable FMM context for `modulus`.
    ///
    /// Per GP, `modulus` must be an odd integer greater than two; even moduli
    /// may return `NotSupported`.
    ///
    /// # Errors
    ///
    /// Returns `OutOfMemory` if the backing storage cannot be allocated, or an
    /// error reported by `TEE_BigIntInitFMMContext1`.
    pub fn try_new(modulus: &'m BigInt) -> Result<Self> {
        let bits = modulus.bit_len();
        // SAFETY: pure size queries.
        let len = unsafe { raw::TEE_BigIntFMMContextSizeInU32(bits as usize) };
        let fmm_len = unsafe { raw::TEE_BigIntFMMSizeInU32(bits as usize) };
        let mut storage = try_allocate_zeroed::<raw::TEE_BigIntFMMContext>(len)?;
        // SAFETY: `storage` is writable for `len` words and `modulus` is a
        // valid, live bigint for the lifetime `'m`.
        tee_check(unsafe {
            raw::TEE_BigIntInitFMMContext1(storage.as_mut_ptr(), len, modulus.storage.as_ptr())
        })?;
        Ok(Self {
            modulus,
            storage,
            fmm_len,
        })
    }

    /// Converts `value` into the FMM representation.
    pub fn to_fmm<'ctx>(&'ctx self, value: &BigInt) -> BigIntFmm<'ctx, 'm> {
        let len = self.fmm_len;
        let mut storage = alloc::vec![0; len];
        // SAFETY: `storage` is writable for `len` words.
        unsafe { raw::TEE_BigIntInitFMM(storage.as_mut_ptr(), len) };
        // SAFETY: all pointers are valid and match the context's modulus.
        unsafe {
            raw::TEE_BigIntConvertToFMM(
                storage.as_mut_ptr(),
                value.storage.as_ptr(),
                self.modulus.storage.as_ptr(),
                self.storage.as_ptr(),
            );
        }
        BigIntFmm {
            storage,
            context: self,
        }
    }

    /// Computes `(base ^ exponent) mod modulus` using this context.
    ///
    /// # Errors
    ///
    /// Returns `OutOfMemory` if the result storage cannot be allocated, or
    /// propagates any error reported by `TEE_BigIntExpMod`.
    pub fn try_exp_mod(&self, base: &BigInt, exponent: &BigInt) -> Result<BigInt> {
        base.try_exp_mod_with_context(exponent, self.modulus, self.storage.as_ptr())
    }
}

/// A value in the fast modular multiplication representation.
///
/// Borrows the [`BigIntFmmContext`] that created it.
pub struct BigIntFmm<'ctx, 'm> {
    storage: Vec<raw::TEE_BigIntFMM>,
    context: &'ctx BigIntFmmContext<'m>,
}

impl BigIntFmm<'_, '_> {
    /// Multiplies two FMM values modulo the context's modulus.
    ///
    /// # Errors
    ///
    /// Returns `BadParameters` if `rhs` was created by a different FMM context,
    /// or `OutOfMemory` if the destination storage cannot be allocated.
    pub fn try_mul(&self, rhs: &Self) -> Result<Self> {
        if !core::ptr::eq(self.context, rhs.context) {
            return Err(ErrorKind::BadParameters.into());
        }
        let len = self.context.fmm_len;
        let mut storage = try_allocate_zeroed::<raw::TEE_BigIntFMM>(len)?;
        // SAFETY: `storage` is writable for `len` words.
        unsafe { raw::TEE_BigIntInitFMM(storage.as_mut_ptr(), len) };
        // SAFETY: all pointers are valid and match the context's modulus.
        unsafe {
            raw::TEE_BigIntComputeFMM(
                storage.as_mut_ptr(),
                self.storage.as_ptr(),
                rhs.storage.as_ptr(),
                self.context.modulus.storage.as_ptr(),
                self.context.storage.as_ptr(),
            );
        }
        Ok(Self {
            storage,
            context: self.context,
        })
    }

    /// Converts this FMM value back to a regular `BigInt`.
    pub fn to_big_int(&self) -> BigInt {
        let mut result = BigInt::allocate_words(self.context.modulus.storage.len());
        // SAFETY: the FMM value was created for the same modulus and all
        // pointers are valid.
        unsafe {
            raw::TEE_BigIntConvertFromFMM(
                result.storage.as_mut_ptr(),
                self.storage.as_ptr(),
                self.context.modulus.storage.as_ptr(),
                self.context.storage.as_ptr(),
            );
        }
        result
    }
}
