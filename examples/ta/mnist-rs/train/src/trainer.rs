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
    nn::loss::CrossEntropyLoss,
    optim::{AdamConfig, GradientsParams, ModuleOptimizer},
    prelude::*,
    store::RecordError,
};
use common::Model;
use proto::mnist::{train::Output, Image};

pub struct Trainer {
    model: Model,
    device: Device,
    optim: ModuleOptimizer,
    lr: f64,
}

impl Trainer {
    pub fn new(device: Device, lr: f64) -> Self {
        let mut seed = [0_u8; 8];
        optee_utee::Random::generate(seed.as_mut_slice());
        device.seed(u64::from_le_bytes(seed));

        Self {
            optim: AdamConfig::new().init(),
            model: Model::new(&device),
            device,
            lr,
        }
    }

    // Originally inspired by the burn/examples/custom-training-loop package.
    // You may refer to
    // https://github.com/tracel-ai/burn/blob/v0.16.0/examples/custom-training-loop
    // for details.
    pub fn train(&mut self, images: &[Image], labels: &[u8]) -> Output {
        let images = Model::images_to_tensors(&self.device, images);
        let targets = Model::labels_to_tensors(&self.device, labels);
        let model = self.model.clone();

        let output = model.forward(images);
        let loss =
            CrossEntropyLoss::new(None, &output.device()).forward(output.clone(), targets.clone());
        let accuracy = accuracy(output, targets);

        // Gradients for the current backward pass
        let grads = loss.backward();
        // Gradients linked to each parameter of the model.
        let grads = GradientsParams::from_grads(grads, &model);
        // Update the model using the optimizer.
        self.model = self.optim.step(self.lr, model, grads);

        Output {
            loss: loss.into_scalar::<f32>(),
            accuracy,
        }
    }

    // Originally inspired by the burn/examples/custom-training-loop package.
    // You may refer to
    // https://github.com/tracel-ai/burn/blob/v0.16.0/examples/custom-training-loop
    // for details.
    pub fn valid(&self, images: &[Image], labels: &[u8]) -> Output {
        // Get the model without autodiff.
        let model_valid = self.model.valid();
        // Inputs must use the plain device as well. Creating them on the autodiff
        // device would route validation through autodiff and retain graph state.
        let device = self.device.clone().without_autodiff();

        let images = Model::images_to_tensors(&device, images);
        let targets = Model::labels_to_tensors(&device, labels);

        let output = model_valid.forward(images);
        let loss =
            CrossEntropyLoss::new(None, &output.device()).forward(output.clone(), targets.clone());
        let accuracy = accuracy(output, targets);

        Output {
            loss: loss.into_scalar::<f32>(),
            accuracy,
        }
    }

    pub fn export(&self) -> Result<Vec<u8>, RecordError> {
        self.model.export()
    }
}

// Originally copied from the burn/crates/no-std-tests package. You may refer
// to https://github.com/tracel-ai/burn/blob/v0.16.0/crates/burn-no-std-test for
// details.
fn accuracy(output: Tensor<2>, targets: Tensor<1, Int>) -> f32 {
    let predictions = output.argmax(1).squeeze_dim::<1>(1);
    let num_predictions: usize = targets.dims().iter().product();
    let num_corrects: f32 = predictions.equal(targets).int().sum().into_scalar();

    num_corrects / num_predictions as f32 * 100.0
}
