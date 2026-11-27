// SPDX-License-Identifier: MIT
//! A tiny linear model with text serialization.

use std::fs;
use std::path::Path;

use crate::{Error, Result};

#[derive(Clone, Debug)]
pub struct ToyModel {
    pub input_dim: usize,
    pub output_dim: usize,
    pub weights: Vec<f32>, // [out][in]
    pub bias: Vec<f32>,    // [out]
}

impl ToyModel {
    pub fn random(input_dim: usize, output_dim: usize, seed: u64) -> Result<Self> {
        if input_dim == 0 || output_dim == 0 {
            return Err(Error::input("model dimensions must be positive"));
        }
        let mut state = seed.max(1);
        let mut next = || {
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            (state.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 11) as f64 / (1u64 << 53) as f64
        };
        let weights = (0..input_dim * output_dim)
            .map(|_| (next() as f32 - 0.5) * 0.5)
            .collect();
        let bias = (0..output_dim)
            .map(|_| (next() as f32 - 0.5) * 0.1)
            .collect();
        Ok(Self {
            input_dim,
            output_dim,
            weights,
            bias,
        })
    }

    pub fn predict(&self, input: &[f32]) -> Result<Vec<f32>> {
        if input.len() != self.input_dim {
            return Err(Error::input("input dimension mismatch"));
        }
        if input.iter().any(|value| !value.is_finite()) {
            return Err(Error::input("input contains a non-finite value"));
        }
        let mut output = self.bias.clone();
        for out in 0..self.output_dim {
            for (index, value) in input.iter().enumerate() {
                output[out] += value * self.weights[out * self.input_dim + index];
            }
        }
        Ok(output)
    }

    pub fn predict_batch(&self, inputs: &[Vec<f32>]) -> Result<Vec<Vec<f32>>> {
        inputs.iter().map(|input| self.predict(input)).collect()
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let mut text = String::from("serving-siren model v1\n");
        text.push_str(&format!("input {}\noutput {}\n", self.input_dim, self.output_dim));
        for value in &self.weights {
            text.push_str(&format!("{value:.9e} "));
        }
        text.push('\n');
        for value in &self.bias {
            text.push_str(&format!("{value:.9e} "));
        }
        text.push('\n');
        fs::write(path, text).map_err(|error| Error::Io(error.to_string()))
    }

    pub fn load(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path).map_err(|error| Error::Io(error.to_string()))?;
        let mut lines = text.lines();
        if lines.next().map(str::trim) != Some("serving-siren model v1") {
            return Err(Error::Format("unrecognized model header".to_string()));
        }
        let input_dim = parse_keyed(lines.next(), "input")?;
        let output_dim = parse_keyed(lines.next(), "output")?;
        let weights_line = lines
            .next()
            .ok_or_else(|| Error::Format("missing weights".to_string()))?;
        let bias_line = lines
            .next()
            .ok_or_else(|| Error::Format("missing bias".to_string()))?;
        let weights: std::result::Result<Vec<f32>, _> =
            weights_line.split_whitespace().map(str::parse).collect();
        let bias: std::result::Result<Vec<f32>, _> =
            bias_line.split_whitespace().map(str::parse).collect();
        let weights = weights.map_err(|_| Error::Format("invalid weight".to_string()))?;
        let bias = bias.map_err(|_| Error::Format("invalid bias".to_string()))?;
        if weights.len() != input_dim * output_dim || bias.len() != output_dim {
            return Err(Error::Format("model array sizes are wrong".to_string()));
        }
        Ok(Self {
            input_dim,
            output_dim,
            weights,
            bias,
        })
    }
}

fn parse_keyed(line: Option<&str>, key: &str) -> Result<usize> {
    let line = line.ok_or_else(|| Error::Format(format!("missing {key} line")))?;
    let value = line
        .trim()
        .strip_prefix(key)
        .ok_or_else(|| Error::Format(format!("missing {key} line")))?
        .trim()
        .parse()
        .map_err(|_| Error::Format(format!("{key} is not an integer")))?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prediction_shape_and_validation() {
        let model = ToyModel::random(3, 2, 7).unwrap();
        let output = model.predict(&[1.0, 2.0, 3.0]).unwrap();
        assert_eq!(output.len(), 2);
        assert!(model.predict(&[1.0]).is_err());
    }
}
