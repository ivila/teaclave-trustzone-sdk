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
use burn::{
    prelude::*,
    store::{ModuleRecord, RecordError},
    tensor::Bytes,
};
use proto::mnist::{Image, IMAGE_SIZE, NUM_CLASSES};

/// This is a simple model designed solely to demonstrate how to train and
/// perform inference, don't use it in production.
#[derive(Module, Debug)]
pub struct Model {
    linear: nn::Linear,
}

impl Model {
    pub fn new(device: &Device) -> Self {
        Self {
            linear: nn::LinearConfig::new(IMAGE_SIZE, NUM_CLASSES).init(device),
        }
    }

    pub fn forward(&self, input: Tensor<2>) -> Tensor<2> {
        self.linear.forward(input)
    }

    pub fn export(&self) -> Result<Vec<u8>, RecordError> {
        let bytes = self.clone().into_record().into_bytes()?;
        Ok(bytes.to_vec())
    }

    pub fn import(device: &Device, record: Vec<u8>) -> Result<Self, RecordError> {
        let record = ModuleRecord::from_bytes(Bytes::from_bytes_vec(record))?;
        Self::new(device).try_load_record(record)
    }
}

impl Model {
    // Originally inspired by the burn/examples/mnist-inference-web package. You
    // may refer to https://github.com/tracel-ai/burn/blob/v0.16.0/examples/mnist-inference-web/src/web.rs
    // for details.
    pub fn image_to_tensor(device: &Device, image: &Image) -> Tensor<2> {
        Self::images_to_tensors(device, core::slice::from_ref(image))
    }

    pub fn images_to_tensors(device: &Device, images: &[Image]) -> Tensor<2> {
        // Normalize input: make between [0,1] and make the mean=0 and std=1
        // values mean=0.1307,std=0.3081 were copied from Pytorch Mist Example
        // https://github.com/pytorch/examples/blob/54f4572509891883a947411fd7239237dd2a39c3/mnist/main.py#L122
        let values = bytemuck::cast_slice::<Image, u8>(images)
            .iter()
            .map(|&pixel| (f32::from(pixel) / 255.0 - 0.1307) / 0.3081)
            .collect::<Vec<f32>>();
        let tensor = TensorData::new(values, [images.len(), IMAGE_SIZE]);
        Tensor::<2>::from_data(tensor, device)
    }

    pub fn labels_to_tensors(device: &Device, labels: &[u8]) -> Tensor<1, Int> {
        let length = labels.len();
        let labels: Vec<i64> = labels.iter().map(|label| i64::from(*label)).collect();
        let targets = TensorData::new(labels, [length]);
        Tensor::<1, Int>::from_data(targets, device)
    }
}
