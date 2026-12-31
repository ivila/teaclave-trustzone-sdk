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

use core::cmp;

use super::BigInt;
use crate::{Result, raw, tee_check};

impl BigInt {
    /// Sets the `bit_index`-th bit of the magnitude.
    ///
    /// # Errors
    ///
    /// Returns `Overflow` if `bit_index` exceeds the current magnitude bit length,
    /// or propagates any other error reported by `TEE_BigIntSetBit`.
    pub fn try_set_bit(&mut self, bit_index: u32, value: bool) -> Result<()> {
        // SAFETY: `self` is an initialized mutable TEE bigint.
        tee_check(unsafe { raw::TEE_BigIntSetBit(self.storage.as_mut_ptr(), bit_index, value) })
    }

    /// Assigns `value` into this value.
    ///
    /// # Errors
    ///
    /// Returns `Overflow` if this value does not have enough capacity.
    pub fn try_assign(&mut self, value: &Self) -> Result<()> {
        // SAFETY: both arguments are initialized TEE bigints.
        tee_check(unsafe {
            raw::TEE_BigIntAssign(self.storage.as_mut_ptr(), value.storage.as_ptr())
        })
    }

    /// Returns the absolute value.
    ///
    /// # Errors
    ///
    /// Returns `OutOfMemory` if the backing storage cannot be allocated, or
    /// propagates any error reported by `TEE_BigIntAbs`.
    pub fn try_abs(&self) -> Result<Self> {
        let mut result = BigInt::try_allocate_words(self.storage.len())?;
        // SAFETY: `result` is sized for the magnitude of `self`.
        tee_check(unsafe {
            raw::TEE_BigIntAbs(result.storage.as_mut_ptr(), self.storage.as_ptr())
        })?;
        Ok(result)
    }

    /// Returns the negated value.
    pub fn neg(&self) -> Self {
        let mut result = BigInt::allocate_words(self.storage.len());
        // SAFETY: negation does not change the magnitude.
        unsafe { raw::TEE_BigIntNeg(result.storage.as_mut_ptr(), self.storage.as_ptr()) };
        result
    }

    /// Returns `self + rhs`.
    pub fn add(&self, rhs: &Self) -> Self {
        let bits = cmp::max(self.capacity_bits(), rhs.capacity_bits()).saturating_add(1);
        let mut result = BigInt::allocate(bits);
        // SAFETY: the destination has one more bit than the larger operand.
        unsafe {
            raw::TEE_BigIntAdd(
                result.storage.as_mut_ptr(),
                self.storage.as_ptr(),
                rhs.storage.as_ptr(),
            )
        };
        result
    }

    /// Returns `self - rhs`.
    pub fn sub(&self, rhs: &Self) -> Self {
        let bits = cmp::max(self.capacity_bits(), rhs.capacity_bits()).saturating_add(1);
        let mut result = BigInt::allocate(bits);
        // SAFETY: the destination has one more bit than the larger operand.
        unsafe {
            raw::TEE_BigIntSub(
                result.storage.as_mut_ptr(),
                self.storage.as_ptr(),
                rhs.storage.as_ptr(),
            )
        };
        result
    }

    /// Returns `self * rhs`.
    pub fn mul(&self, rhs: &Self) -> Self {
        let bits = self.capacity_bits().saturating_add(rhs.capacity_bits());
        let mut result = BigInt::allocate(bits);
        // SAFETY: the destination has enough capacity for the product.
        unsafe {
            raw::TEE_BigIntMul(
                result.storage.as_mut_ptr(),
                self.storage.as_ptr(),
                rhs.storage.as_ptr(),
            )
        };
        result
    }

    /// Returns `self * self`.
    pub fn square(&self) -> Self {
        let bits = self.capacity_bits().saturating_mul(2);
        let mut result = BigInt::allocate(bits);
        // SAFETY: the destination has enough capacity for the square.
        unsafe { raw::TEE_BigIntSquare(result.storage.as_mut_ptr(), self.storage.as_ptr()) };
        result
    }

    /// Divides `self` by `rhs`, returning `(quotient, remainder)`.
    ///
    /// Per GP, `rhs` must not be zero.
    pub fn div_rem(&self, rhs: &Self) -> (Self, Self) {
        let mut quotient = BigInt::allocate_words(self.storage.len());
        let mut remainder = BigInt::allocate_words(rhs.storage.len());
        // SAFETY: both destinations are sized for the quotient and remainder.
        unsafe {
            raw::TEE_BigIntDiv(
                quotient.storage.as_mut_ptr(),
                remainder.storage.as_mut_ptr(),
                self.storage.as_ptr(),
                rhs.storage.as_ptr(),
            );
        }
        (quotient, remainder)
    }

    /// Returns the quotient of `self / rhs`.
    pub fn div(&self, rhs: &Self) -> Self {
        self.div_rem(rhs).0
    }

    /// Returns the truncated remainder of `self / rhs`.
    pub fn rem(&self, rhs: &Self) -> Self {
        self.div_rem(rhs).1
    }

    /// Returns `self mod modulus` in `[0, modulus)`.
    ///
    /// This wraps `TEE_BigIntMod`, but Rust cannot use `mod` as a method name
    /// because it is a keyword. `rem_euclid` matches Rust's standard library
    /// naming and semantics: the result is always in `[0, modulus)`, unlike
    /// [`BigInt::rem`] which wraps `TEE_BigIntDiv` and keeps the dividend's sign.
    ///
    /// Per GP, `modulus` must be greater than one.
    pub fn rem_euclid(&self, modulus: &Self) -> Self {
        let mut result = BigInt::allocate_words(modulus.storage.len());
        // SAFETY: the destination is sized for the modulus.
        unsafe {
            raw::TEE_BigIntMod(
                result.storage.as_mut_ptr(),
                self.storage.as_ptr(),
                modulus.storage.as_ptr(),
            )
        };
        result
    }

    /// Returns `(self + rhs) mod modulus`.
    ///
    /// Per GP, `modulus` must be greater than one and operands must be
    /// normalized to `[0, modulus)`.
    pub fn add_mod(&self, rhs: &Self, modulus: &Self) -> Self {
        let mut result = BigInt::allocate_words(modulus.storage.len());
        // SAFETY: the destination is sized for the modulus.
        unsafe {
            raw::TEE_BigIntAddMod(
                result.storage.as_mut_ptr(),
                self.storage.as_ptr(),
                rhs.storage.as_ptr(),
                modulus.storage.as_ptr(),
            );
        }
        result
    }

    /// Returns `(self - rhs) mod modulus`.
    ///
    /// Per GP, `modulus` must be greater than one and operands must be
    /// normalized to `[0, modulus)`.
    pub fn sub_mod(&self, rhs: &Self, modulus: &Self) -> Self {
        let mut result = BigInt::allocate_words(modulus.storage.len());
        // SAFETY: the destination is sized for the modulus.
        unsafe {
            raw::TEE_BigIntSubMod(
                result.storage.as_mut_ptr(),
                self.storage.as_ptr(),
                rhs.storage.as_ptr(),
                modulus.storage.as_ptr(),
            );
        }
        result
    }

    /// Returns `(self * rhs) mod modulus`.
    ///
    /// Per GP, `modulus` must be greater than one and operands must be
    /// normalized to `[0, modulus)`.
    pub fn mul_mod(&self, rhs: &Self, modulus: &Self) -> Self {
        let mut result = BigInt::allocate_words(modulus.storage.len());
        // SAFETY: the destination is sized for the modulus.
        unsafe {
            raw::TEE_BigIntMulMod(
                result.storage.as_mut_ptr(),
                self.storage.as_ptr(),
                rhs.storage.as_ptr(),
                modulus.storage.as_ptr(),
            );
        }
        result
    }

    /// Returns `(self * self) mod modulus`.
    ///
    /// Per GP, `modulus` must be greater than one and operands must be
    /// normalized to `[0, modulus)`.
    pub fn square_mod(&self, modulus: &Self) -> Self {
        let mut result = BigInt::allocate_words(modulus.storage.len());
        // SAFETY: the destination is sized for the modulus.
        unsafe {
            raw::TEE_BigIntSquareMod(
                result.storage.as_mut_ptr(),
                self.storage.as_ptr(),
                modulus.storage.as_ptr(),
            );
        }
        result
    }

    /// Returns the modular inverse of `self` modulo `modulus`.
    ///
    /// Per GP, `modulus` must be greater than one, `self` must be normalized to
    /// `[1, modulus)`, and `gcd(self, modulus)` must be one; otherwise the
    /// result is unreliable.
    pub fn inv_mod(&self, modulus: &Self) -> Self {
        let mut result = BigInt::allocate_words(modulus.storage.len());
        // SAFETY: the destination is sized for the modulus; operand constraints
        // follow the GP contract of TEE_BigIntInvMod.
        unsafe {
            raw::TEE_BigIntInvMod(
                result.storage.as_mut_ptr(),
                self.storage.as_ptr(),
                modulus.storage.as_ptr(),
            );
        }
        result
    }

    /// Returns `(self ^ exponent) mod modulus`.
    ///
    /// Per GP, `self` must be normalized to `[0, modulus)`, `exponent` must be
    /// non-negative, and `modulus` must be an odd integer greater than two.
    ///
    /// # Errors
    ///
    /// Returns `OutOfMemory` if the result storage cannot be allocated, or
    /// propagates any error reported by `TEE_BigIntExpMod`.
    pub fn try_exp_mod(&self, exponent: &Self, modulus: &Self) -> Result<Self> {
        self.try_exp_mod_with_context(exponent, modulus, core::ptr::null())
    }

    /// Returns whether `self` and `rhs` are relatively prime.
    pub fn is_relative_prime(&self, rhs: &Self) -> bool {
        // SAFETY: both arguments are initialized TEE bigints.
        unsafe { raw::TEE_BigIntRelativePrime(self.storage.as_ptr(), rhs.storage.as_ptr()) }
    }

    /// Computes the extended GCD, returning `(gcd, u, v)` such that
    /// `u * self + v * rhs = gcd`.
    ///
    /// Per GP, `self` and `rhs` must not both be zero.
    pub fn extended_gcd(&self, rhs: &Self) -> (Self, Self, Self) {
        let words = cmp::max(self.storage.len(), rhs.storage.len());
        let coeff_words = words.saturating_add(1);
        let mut gcd = BigInt::allocate_words(words);
        let mut u = BigInt::allocate_words(coeff_words);
        let mut v = BigInt::allocate_words(coeff_words);
        // SAFETY: all destinations have enough capacity for the extended GCD.
        unsafe {
            raw::TEE_BigIntComputeExtendedGcd(
                gcd.storage.as_mut_ptr(),
                u.storage.as_mut_ptr(),
                v.storage.as_mut_ptr(),
                self.storage.as_ptr(),
                rhs.storage.as_ptr(),
            );
        }
        (gcd, u, v)
    }

    /// Runs the probabilistic primality test on this value.
    ///
    /// Returns `true` only when `TEE_BigIntIsProbablePrime` returns `1`. GP
    /// defines `0` as composite, `1` as guaranteed prime, and `-1` as
    /// non-conclusive, so `-1` (and implementation error values) return
    /// `false`. OP-TEE 4.11 maps the mbedTLS test result to `0` or `1`, with
    /// `1` meaning probably prime, so on that backend `true` is probabilistic
    /// rather than proven primality.
    pub fn is_probable_prime(&self, confidence_level: u32) -> bool {
        // SAFETY: `self` is an initialized TEE bigint.
        unsafe { raw::TEE_BigIntIsProbablePrime(self.storage.as_ptr(), confidence_level) == 1 }
    }

    /// Shifts the magnitude right by `bits`.
    pub fn shift_right(&self, bits: usize) -> Self {
        let mut result = BigInt::allocate_words(self.storage.len());
        // SAFETY: shifting right never increases the magnitude.
        unsafe {
            raw::TEE_BigIntShiftRight(result.storage.as_mut_ptr(), self.storage.as_ptr(), bits)
        };
        result
    }
}
