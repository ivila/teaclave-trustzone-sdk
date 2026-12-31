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

use core::cmp::Ordering;

use super::{BigInt, storage_len_for_bits};
use crate::{Result, raw};

/// Sign of a [`BigInt`].
#[repr(i32)]
#[derive(Clone, Copy, Debug, Eq, PartialEq, num_enum::IntoPrimitive)]
pub enum Sign {
    /// Negative value.
    Negative = raw::BIGINT_SIGN_NEGATIVE,
    /// Zero or positive value.
    Positive = raw::BIGINT_SIGN_POSITIVE,
}

impl From<i32> for Sign {
    fn from(value: i32) -> Self {
        // GP only distinguishes sign < 0 from sign >= 0.
        if value < 0 {
            Self::Negative
        } else {
            Self::Positive
        }
    }
}

impl BigInt {
    /// Returns a zero value with capacity for at least `capacity_bits` bits.
    ///
    /// The capacity is rounded up to a whole number of 32-bit words.
    ///
    /// # Errors
    ///
    /// Returns `OutOfMemory` if the backing storage cannot be allocated.
    pub fn try_zero(capacity_bits: u32) -> Result<Self> {
        Self::try_allocate_words(storage_len_for_bits(capacity_bits))
    }

    /// Returns the magnitude in bits (zero for the value zero).
    pub fn bit_len(&self) -> u32 {
        // SAFETY: `self` is an initialized TEE bigint.
        unsafe { raw::TEE_BigIntGetBitCount(self.storage.as_ptr()) }
    }

    /// Returns whether the value is zero.
    pub fn is_zero(&self) -> bool {
        self.compare_i32(0) == Ordering::Equal
    }

    /// Returns the sign of this value.
    pub fn sign(&self) -> Sign {
        if self.compare_i32(0) == Ordering::Less {
            Sign::Negative
        } else {
            Sign::Positive
        }
    }

    /// Returns whether the `bit_index`-th bit of the magnitude is set.
    pub fn bit(&self, bit_index: u32) -> bool {
        // SAFETY: `self` is an initialized TEE bigint.
        unsafe { raw::TEE_BigIntGetBit(self.storage.as_ptr(), bit_index) }
    }

    /// Compares the value with a signed 32-bit integer.
    pub fn compare_i32(&self, value: i32) -> Ordering {
        // SAFETY: `self` is an initialized TEE bigint.
        let result = unsafe { raw::TEE_BigIntCmpS32(self.storage.as_ptr(), value) };
        result.cmp(&0)
    }
}

impl PartialEq for BigInt {
    fn eq(&self, other: &Self) -> bool {
        // SAFETY: both arguments are initialized TEE bigints.
        unsafe { raw::TEE_BigIntCmp(self.storage.as_ptr(), other.storage.as_ptr()) == 0 }
    }
}

impl Eq for BigInt {}

impl PartialOrd for BigInt {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for BigInt {
    fn cmp(&self, other: &Self) -> Ordering {
        // SAFETY: both arguments are initialized TEE bigints.
        let result = unsafe { raw::TEE_BigIntCmp(self.storage.as_ptr(), other.storage.as_ptr()) };
        result.cmp(&0)
    }
}
