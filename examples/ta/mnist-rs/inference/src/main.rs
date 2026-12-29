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

#![no_std]
#![no_main]
extern crate alloc;

use burn::prelude::Device;

use common::Model;
use optee_utee::prelude::*;
use optee_utee::{ErrorKind, Result};
use proto::mnist::Image;
use spin::Mutex;

static MODEL: Mutex<Option<Model>> = Mutex::new(Option::None);

#[ta_create]
fn create() -> Result<()> {
    trace_println!("[+] TA create");
    Ok(())
}

#[ta_open_session]
fn open_session(
    (p0, _, _, _): &mut (
        ParameterMemrefInput<'_>,
        ParameterNone,
        ParameterNone,
        ParameterNone,
    ),
) -> Result<()> {
    let mut model = MODEL.lock();
    let device = Device::flex();
    model.replace(Model::import(&device, p0.read_to_vec()).map_err(|err| {
        trace_println!("import failed: {:?}", err);
        ErrorKind::BadParameters
    })?);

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

#[ta_invoke_command]
fn invoke_command(
    _cmd_id: u32,
    (p0, p1, _, _): &mut (
        ParameterMemrefInput<'_>,
        ParameterMemrefOutput<'_>,
        ParameterNone,
        ParameterNone,
    ),
) -> Result<()> {
    trace_println!("[+] TA invoke command");
    let input_buf = p0.read_to_vec();
    let images: &[Image] =
        bytemuck::try_cast_slice(&input_buf).map_err(|_| ErrorKind::BadParameters)?;
    let device = Device::flex();
    let input = Model::images_to_tensors(&device, images);

    let output = MODEL
        .lock()
        .as_ref()
        .ok_or(ErrorKind::CorruptObject)?
        .forward(input);
    let result: alloc::vec::Vec<u8> = output
        .argmax(1)
        .iter_dim(0)
        .map(|v| v.into_scalar::<i32>() as u8)
        .collect();
    p1.set_output(result)
}

include!(concat!(env!("OUT_DIR"), "/user_ta_header.rs"));
