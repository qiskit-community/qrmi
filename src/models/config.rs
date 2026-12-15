// This code is part of Qiskit.
//
// (C) Copyright IBM 2025-2026
// (C) Copyright UKRI-STFC (Hartree Centre) 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

#![allow(dead_code)]

use anyhow::{bail, Result};
use std::collections::HashMap;
use std::fs::File;
use std::io::prelude::*;
use std::io::BufReader;

/// QRMI resource types
#[repr(C)]
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ResourceType {
    /// IBM Quantum System
    IBMQuantumSystem,
    /// IBM Quantum Compute Service
    IBMQuantumComputeService,
    /// Pasqal Cloud
    PasqalCloud,
    // Pasqal Local
    PasqalLocal,
    /// Alice Bob Felis
    AliceBobFelis,
    // IQM Server
    IQMServer,
    // OQTOPUS
    OQTOPUS,
    /// Maestro Local
    MaestroLocal,
}
impl<'de> serde::Deserialize<'de> for ResourceType {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        ResourceType::from_qpu_type_str(&s).ok_or_else(|| {
            serde::de::Error::unknown_variant(
                &s,
                &[
                    "ibm-quantum-system",
                    "ibm-quantum-compute-service",
                    "pasqal-cloud",
                    "pasqal-local",
                    "alice-bob-felis",
                    "iqm-server",
                    "oqtopus",
                    "maestro-local",
                ],
            )
        })
    }
}
impl ResourceType {
    pub fn as_str(&self) -> &str {
        match self {
            ResourceType::IBMQuantumSystem => "ibm-quantum-system",
            ResourceType::IBMQuantumComputeService => "ibm-quantum-compute-service",
            ResourceType::PasqalCloud => "pasqal-cloud",
            ResourceType::PasqalLocal => "pasqal-local",
            ResourceType::AliceBobFelis => "alice-bob-felis",
            ResourceType::IQMServer => "iqm-server",
            ResourceType::OQTOPUS => "oqtopus",
            ResourceType::MaestroLocal => "maestro-local",
        }
    }

    /// Parses one of QRMI's `qpu_type` strings (e.g. as used in the
    /// `QRMI_JOB_QPU_TYPES` environment variable, or the `"type"` field of a
    /// `qrmi_config.json` resource definition) into a `ResourceType`.
    ///
    /// Returns `None` for an unrecognized string, rather than an error,
    /// since callers iterating over a job's QPU list generally want to warn
    /// and skip an unsupported entry rather than abort the whole scan.
    pub fn from_qpu_type_str(s: &str) -> Option<Self> {
        match s {
            "ibm-quantum-system" => Some(ResourceType::IBMQuantumSystem),
            "ibm-quantum-compute-service" => Some(ResourceType::IBMQuantumComputeService),
            "pasqal-cloud" => Some(ResourceType::PasqalCloud),
            "pasqal-local" => Some(ResourceType::PasqalLocal),
            "alice-bob-felis" => Some(ResourceType::AliceBobFelis),
            "iqm-server" => Some(ResourceType::IQMServer),
            "oqtopus" => Some(ResourceType::OQTOPUS),
            "maestro-local" => Some(ResourceType::MaestroLocal),
            _ => None,
        }
    }
}

/// A QRMI resource definition
#[derive(Debug, Clone, serde::Deserialize)]
pub struct ResourceDef {
    /// resource name
    pub name: String,

    /// resource type
    pub r#type: ResourceType,

    /// If true, backends are discovered dynamically via ResourceProvider.
    /// If false (default), this is a static resource definition.
    #[serde(default)]
    pub is_dynamic: bool,

    /// environment variables
    pub environment: HashMap<String, String>,

    /// Attributes of environment variables, keyed by variable name, e.g.
    /// `{"QRMI_IBM_QCS_IAM_APIKEY": ["credential"]}`. Optional. QRMI does not
    /// interpret the attribute names; see [`ResourceDef::env_has_attribute`].
    #[serde(default)]
    pub environment_attributes: HashMap<String, Vec<String>>,
}

impl ResourceDef {
    /// Returns true if this resource definition is dynamic (i.e. backends are
    /// discovered via ResourceProvider::resources()).
    pub fn is_dynamic(&self) -> bool {
        self.is_dynamic
    }

    /// Returns true if the environment variable `key` has the attribute `name`
    /// in `environment_attributes`. `key` is the variable name as written in
    /// qrmi_config.json, without the `<resource_id>_` prefix.
    pub fn env_has_attribute(&self, key: &str, name: &str) -> bool {
        self.environment_attributes
            .get(key)
            .is_some_and(|attrs| attrs.iter().any(|a| a == name))
    }
}

/// A set of QRMI resource definitions
#[derive(Debug, Clone, serde::Deserialize)]
pub struct ResourceDefs {
    /// resource name
    pub resources: Vec<ResourceDef>,
}

/// QRMI configuration file
///
/// # Example
///
/// ```no_run
/// use qrmi::models::Config;
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let config = Config::load("./qrmi_example_config.json")?;
///
/// if let Some(resource) = config.resource_map.get("ibm_osaka") {
///     println!("Found resource: {}", resource.name);
///     println!("Type: {:?}", resource.r#type);
///     for (key, value) in &resource.environment {
///         println!("Environment variable: {}={}", key, value);
///     }
/// }
/// # Ok(())
/// # }
/// ```
pub struct Config {
    pub resource_map: HashMap<String, ResourceDef>,
}
impl Config {
    pub fn load(filename: &str) -> Result<Config> {
        let f = match File::open(filename) {
            Ok(v) => v,
            Err(err) => {
                bail!("Failed to open {}. reason = {}", filename, err);
            }
        };

        // reads qrmi_config.json and parse it.
        let mut buf_reader = BufReader::new(f);
        let mut config_json_str = String::new();
        buf_reader.read_to_string(&mut config_json_str)?;
        // returns Err if fails to parse a file - invalid JSON, invalid resource type etc.
        let items = serde_json::from_str::<ResourceDefs>(&config_json_str)?;
        let mut item_map: HashMap<String, ResourceDef> = HashMap::new();
        for item in items.resources {
            item_map.insert(item.name.clone(), item);
        }
        Ok(Self {
            resource_map: item_map,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_reads_environment_attributes() {
        let path =
            std::env::temp_dir().join(format!("qrmi_config_test_{}.json", std::process::id()));
        std::fs::write(
            &path,
            r#"{ "resources": [
                {
                    "name": "ibm_kingston",
                    "type": "ibm-quantum-compute-service",
                    "environment": {
                        "QRMI_IBM_QCS_IAM_APIKEY": "xxxx",
                        "QRMI_IBM_QCS_SERVICE_CRN": "crn"
                    },
                    "environment_attributes": {
                        "QRMI_IBM_QCS_IAM_APIKEY": ["credential"],
                        "QRMI_IBM_QCS_SERVICE_CRN": ["credential"]
                    }
                },
                {
                    "name": "garnet",
                    "type": "iqm-server",
                    "environment": { "QRMI_IQM_ISA_TOKEN": "yyyy" }
                }
            ] }"#,
        )
        .unwrap();
        let config = Config::load(path.to_str().unwrap()).unwrap();
        std::fs::remove_file(&path).unwrap();

        let expected: HashMap<String, Vec<String>> = HashMap::from([
            ("QRMI_IBM_QCS_IAM_APIKEY".into(), vec!["credential".into()]),
            ("QRMI_IBM_QCS_SERVICE_CRN".into(), vec!["credential".into()]),
        ]);
        assert_eq!(
            config.resource_map["ibm_kingston"].environment_attributes,
            expected
        );

        // A resource without the block loads with no attributes.
        assert!(config.resource_map["garnet"]
            .environment_attributes
            .is_empty());
    }
}
