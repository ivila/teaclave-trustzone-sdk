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

#![cfg_attr(not(feature = "std"), no_std)]
#![no_main]

use core::cmp::Ordering;

use optee_utee::prelude::*;
use optee_utee::BigInt;
use optee_utee::{ErrorKind, Result};
use proto::big_int::Command;

#[ta_create]
fn create() -> Result<()> {
    trace_println!("[+] TA create");
    Ok(())
}

#[ta_open_session]
fn open_session(_params: &mut ParametersNone) -> Result<()> {
    trace_println!("[+] TA open session");
    Ok(())
}

#[ta_close_session]
fn close_session() {
    trace_println!("[+] TA close session");
}

#[ta_destroy]
fn destroy() {
    trace_println!("[+] TA destroy");
}

fn compare(n0: &BigInt, n1: &BigInt) -> Result<()> {
    match n0.cmp(n1) {
        Ordering::Equal => trace_println!("{:?} == {:?}.", n0, n1),
        Ordering::Greater => trace_println!("{:?} > {:?}.", n0, n1),
        Ordering::Less => trace_println!("{:?} < {:?}.", n0, n1),
    }
    Ok(())
}

fn convert(n0: &BigInt, n1: &BigInt) -> Result<()> {
    trace_println!("{:?} in u8 array is {:x?}.", n0, n0.try_to_be_bytes()?);
    trace_println!("{:?} in i32 is {}.", n1, n1.try_to_i32()?);
    Ok(())
}

fn add(n0: &BigInt, n1: &BigInt) -> Result<()> {
    let res = n0.add(n1);
    trace_println!("{:?} + {:?} = {:?}.", n0, n1, res);
    Ok(())
}

fn sub(n0: &BigInt, n1: &BigInt) -> Result<()> {
    let res = n0.sub(n1);
    trace_println!("{:?} - {:?} = {:?}.", n0, n1, res);
    Ok(())
}

fn multiply(n0: &BigInt, n1: &BigInt) -> Result<()> {
    let res = n0.mul(n1);
    trace_println!("{:?} * {:?} = {:?}.", n0, n1, res);
    Ok(())
}

fn divide(n0: &BigInt, n1: &BigInt) -> Result<()> {
    let (quot, rem) = n0.div_rem(n1);
    trace_println!("{:?} / {:?} = {:?}, remainders {:?}.", n0, n1, quot, rem);
    Ok(())
}

fn module(n0: &BigInt, n1: &BigInt) -> Result<()> {
    let res = n0.rem_euclid(n1);
    trace_println!("{:?} % {:?} = {:?}.", n0, n1, res);
    Ok(())
}

#[ta_invoke_command]
fn invoke_command(cmd_id: u32, (p0, p1, _, _): &mut ParametersAny<'_>) -> Result<()> {
    trace_println!("[+] TA invoke command");
    let n0_buffer = p0.as_memref_input()?;
    let n1_value = p1.as_value_input()?;

    let n0_input = n0_buffer.read_to_vec();
    let n0 = BigInt::try_from_be_bytes(&n0_input)?;
    let n1 = BigInt::from_i32(n1_value.get_a() as i32);

    match Command::from(cmd_id) {
        Command::Compare => compare(&n0, &n1),
        Command::Convert => convert(&n0, &n1),
        Command::Add => add(&n0, &n1),
        Command::Sub => sub(&n0, &n1),
        Command::Multiply => multiply(&n0, &n1),
        Command::Divide => divide(&n0, &n1),
        Command::Module => module(&n0, &n1),
        _ => Err(ErrorKind::BadParameters.into()),
    }
}

include!(concat!(env!("OUT_DIR"), "/user_ta_header.rs"));
