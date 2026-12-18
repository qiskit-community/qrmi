// This code is part of Qiskit.
//
// (C) Copyright IBM, Pasqal 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

use crate::common::{required_env, resolve_opt, resolve_opt_required};
use crate::models::{
    Payload, ResourceCapacity, ResourceStatus, ResourceStatusCode, ResourceType, Target,
    TaskResult, TaskStatus,
};
use crate::{QrmiError, QuantumResource, Result};
use log::warn;
use pasqal_local_api::{Client, ClientBuilder, JobStatus, ResourceState};
use std::collections::HashMap;

use async_trait::async_trait;

/// QRMI implementation for Pasqal Local
pub struct PasqalLocal {
    pub(crate) api_client: Client,
    pub(crate) backend_name: String,
    pub(crate) job_uid: Option<i32>,
    pub(crate) job_id: Option<String>,
    pub(crate) acquisition_token: Option<String>,
}

impl PasqalLocal {
    /// Constructs a QRMI to access Pasqal on prem QPU
    ///
    /// # Arguments
    ///
    /// * `backend_name` - The name of the backend/device to use
    ///
    /// # Environment variables
    /// * `QRMI_JOB_UID`: uid of the scheduler job. Only required by `acquire()`.
    /// * `QRMI_JOB_ID`: id of the scheduler job. Only required by `acquire()`.
    /// * `<backend_name>_QRMI_WARDEN_URL`: URL of the pasqd middleware (warden).
    ///   Falls back to the deprecated `<backend_name>_QRMI_URL` if not set.
    /// * `<backend_name>_QRMI_JOB_ACQUISITION_TOKEN`: Warden session used by
    ///   `task_start()`, and by `release()` when called with an empty ID.
    /// * `<backend_name>_QRMI_MUNGE_UID_RESTRICTION`: optional UID that alone
    ///   may decode the minted munge credentials (typically Warden's UID).
    ///
    pub fn new(backend_name: &str) -> Result<Self> {
        Self::from_opt(backend_name, None)
    }

    /// Constructs a QRMI to access Pasqal on prem QPU from a config map,
    /// instead of environment variables.
    ///
    /// Accepts the same keys as [`Self::new`]'s environment variables,
    /// minus the `<backend_name>_` prefix. Each key also accepts its fully
    /// lowercased form (e.g. `qrmi_warden_url`) as a fallback if the
    /// exact-case key isn't present in the map.
    pub fn from_config(backend_name: &str, config: HashMap<String, String>) -> Result<Self> {
        Self::from_opt(backend_name, Some(&config))
    }

    /// Shared parsing logic for [`Self::new`] (`config: None`, reads OS
    /// environment variables) and [`Self::from_config`] (`config: Some`,
    /// reads the given map). The two differ only in where a value comes
    /// from.
    fn from_opt(backend_name: &str, config: Option<&HashMap<String, String>>) -> Result<Self> {
        // Env vars are per-instance (`<backend_name>_QRMI_...`); config map
        // keys use the same name minus that prefix.
        let prefix = if config.is_some() {
            String::new()
        } else {
            format!("{backend_name}_")
        };
        let warden_url_var = format!("{prefix}QRMI_WARDEN_URL");
        let legacy_url_var = format!("{prefix}QRMI_URL");
        let url = match resolve_opt_required(&warden_url_var, config) {
            Ok(url) => url,
            Err(err) => match resolve_opt(&legacy_url_var, config) {
                Some(url) => {
                    warn!("{legacy_url_var} is deprecated, please use {warden_url_var} instead.");
                    url
                }
                None => return Err(err),
            },
        };
        let job_uid_str = resolve_opt("QRMI_JOB_UID", config);
        let job_uid = job_uid_str
            .map(|uid| {
                uid.parse::<i32>().map_err(|source| QrmiError::ParseError {
                    name: "QRMI_JOB_UID".to_string(),
                    value: uid,
                    source: Box::new(source),
                })
            })
            .transpose()?;

        let job_id = resolve_opt("QRMI_JOB_ID", config);
        let acquisition_token = resolve_opt(&format!("{prefix}QRMI_JOB_ACQUISITION_TOKEN"), config);

        let uid_restriction_var = format!("{prefix}QRMI_MUNGE_UID_RESTRICTION");
        let mut builder = ClientBuilder::new(url);
        if let Some(uid) = resolve_opt(&uid_restriction_var, config) {
            let uid = uid.parse::<u32>().map_err(|source| QrmiError::ParseError {
                name: uid_restriction_var,
                value: uid,
                source: Box::new(source),
            })?;
            builder = builder.with_munge_uid_restriction(uid);
        }

        Ok(Self {
            api_client: builder.build().unwrap(),
            backend_name: backend_name.to_string(),
            job_uid,
            job_id,
            acquisition_token,
        })
    }

    /// Returns the Warden session given at construction, else
    /// `<backend_name>_QRMI_JOB_ACQUISITION_TOKEN` (set after acquisition).
    pub(crate) fn acquisition_token(&self) -> Result<String> {
        match &self.acquisition_token {
            Some(token) => Ok(token.clone()),
            None => required_env(format!("{}_QRMI_JOB_ACQUISITION_TOKEN", self.backend_name)),
        }
    }
}

#[async_trait]
impl QuantumResource for PasqalLocal {
    async fn resource_id(&mut self) -> Result<String> {
        Ok(self.backend_name.clone())
    }

    async fn resource_type(&mut self) -> Result<ResourceType> {
        Ok(ResourceType::PasqalLocal)
    }

    async fn is_accessible(&mut self) -> Result<bool> {
        let accessible = self.api_client.get_accessible().await?;
        Ok(accessible.is_accessible)
    }

    async fn status(&mut self) -> Result<ResourceStatus> {
        let resp = self.api_client.get_status_summary().await?;
        Ok(ResourceStatus {
            status: match resp.status {
                ResourceState::Online => ResourceStatusCode::Online,
                ResourceState::Offline => ResourceStatusCode::Offline,
                ResourceState::Paused => ResourceStatusCode::Paused,
            },
            status_reason: resp.status_reason,
            healthy: resp.healthy,
            busy: Some(resp.busy),
            capacity: resp.capacity.map(|c| ResourceCapacity {
                available_slots: c.available_slots,
                max_slots: c.max_slots,
            }),
            pending_job_count: Some(resp.pending_job_count),
        })
    }

    async fn acquire(&mut self) -> Result<String> {
        let (Some(job_uid), Some(job_id)) = (self.job_uid, self.job_id.as_deref()) else {
            let missing = match (self.job_uid, &self.job_id) {
                (None, None) => "QRMI_JOB_UID and QRMI_JOB_ID",
                (None, _) => "QRMI_JOB_UID",
                _ => "QRMI_JOB_ID",
            };
            return Err(QrmiError::InvalidConfig(format!(
                "{missing} must be set to acquire"
            )));
        };
        let session = self.api_client.create_session(job_uid, job_id).await?;
        Ok(session.id)
    }

    async fn release(&mut self, id: &str) -> Result<()> {
        let session_id = if id.is_empty() {
            self.acquisition_token()?
        } else {
            id.to_string()
        };
        self.api_client.revoke_session(&session_id).await?;
        Ok(())
    }

    async fn task_start(&mut self, payload: Payload) -> Result<String> {
        let session_id = self.acquisition_token()?;

        let Payload::PasqalCloud { sequence, job_runs } = payload else {
            return Err(QrmiError::UnsupportedPayload(format!("{payload:?}")));
        };
        let job = self
            .api_client
            .create_job(sequence, job_runs, &session_id)
            .await?;
        Ok(job.id.to_string())
    }

    async fn task_stop(&mut self, task_id: &str) -> Result<()> {
        self.api_client.cancel_job(task_id).await?;
        Ok(())
    }

    async fn task_status(&mut self, task_id: &str) -> Result<TaskStatus> {
        let job = self.api_client.get_job(task_id).await?;
        Ok(match job.status {
            JobStatus::Pending => TaskStatus::Queued,
            JobStatus::Running => TaskStatus::Running,
            JobStatus::Done => TaskStatus::Completed,
            JobStatus::Canceled => TaskStatus::Cancelled,
            JobStatus::Error => TaskStatus::Failed,
        })
    }

    async fn task_result(&mut self, task_id: &str) -> Result<TaskResult> {
        let job = self.api_client.get_job(task_id).await?;
        let Some(results) = job.results else {
            return Err(QrmiError::TaskNotReady {
                task_id: task_id.to_string(),
                reason: format!("results not available (current status: {:?})", job.status),
            });
        };
        super::build_task_result(&results, job.sequence)
    }

    async fn task_logs(&mut self, task_id: &str) -> Result<String> {
        let resp = self.api_client.get_task_logs(task_id).await?;
        Ok(resp.logs)
    }

    async fn target(&mut self) -> Result<Target> {
        let resp = self.api_client.get_device_specs().await?;
        Ok(Target { value: resp })
    }

    async fn metadata(&mut self) -> HashMap<String, String> {
        let mut metadata: HashMap<String, String> = HashMap::new();
        metadata.insert("backend_name".to_string(), self.backend_name.clone());
        metadata
    }
}

#[cfg(test)]
#[path = "tests/local.rs"]
mod tests;
