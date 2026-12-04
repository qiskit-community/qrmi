// This code is part of Qiskit.
//
// (C) Copyright IBM 2025
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! QRMI implementations for Pasqal Cloud Services and Pasqal Local

mod cloud;
mod cloud_config;
pub mod error;
mod local;

pub use self::cloud::PasqalCloud;
pub use self::local::PasqalLocal;

use crate::models::TaskResult;
use crate::Result;
use error::PasqalError;

/// Builds a Pasqal task result as `{"counter": ..., "sequence": "<Pulser abstract repr>"}`.
/// Carrying the sequence lets a client rebuild `pulser.Results` from the task ID
/// alone, e.g. from a later session than the one that submitted it.
/// `sequence` is `null` when the backend does not return it (older Warden versions,
/// the CUDA-Q cloud endpoint), so counter-only clients such as CUDA-Q keep working.
pub(crate) fn build_task_result(results: &str, sequence: Option<String>) -> Result<TaskResult> {
    let results: serde_json::Value = serde_json::from_str(results)?;
    let counter = results
        .get("counter")
        .ok_or_else(|| PasqalError::InvalidResults(format!("no 'counter' in {results}")))?;
    Ok(TaskResult {
        value: serde_json::json!({ "counter": counter, "sequence": sequence }).to_string(),
    })
}

#[cfg(test)]
#[path = "pasqal/tests/task_result.rs"]
mod tests;
