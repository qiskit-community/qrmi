# This code is part of Qiskit.
#
# (C) Copyright 2025-2026 Pasqal. All Rights Reserved.
#
# This code is licensed under the Apache License, Version 2.0. You may
# obtain a copy of this license in the LICENSE.txt file in the root directory
# of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
#
# Any modifications or derivative works of this code must retain this
# copyright notice, and modified files need to carry a notice indicating
# that they have been altered from the originals.
"""Pulser remote connection backed by QRMI calls."""

from __future__ import annotations

import json
from json import JSONDecodeError
import logging
import time
from typing import Any, Mapping, Sequence

import pulser
from pulser.abstract_repr import deserialize_device
from pulser.exceptions.serialization import DeserializeDeviceError
from pulser.backend.remote import (
    BatchStatus,
    JobParams,
    JobStatus,
    RemoteConnection,
    RemoteResults,
    RemoteResultsError,
)
from pulser.devices import Device
from pulser.backend.results import Results

from qrmi import Payload, QuantumResource, QRMIService, TaskStatus, ResourceType  # type: ignore

logger = logging.getLogger(__name__)

_QRMI_TASK_STATUS_MAP: dict[TaskStatus, JobStatus] = {
    TaskStatus.Queued: JobStatus.PENDING,
    TaskStatus.Running: JobStatus.RUNNING,
    TaskStatus.Completed: JobStatus.DONE,
    TaskStatus.Failed: JobStatus.ERROR,
    TaskStatus.Cancelled: JobStatus.CANCELED,
}

JOB_EXECUTION_POLLING_INTERVAL_S = 1

_COMPATIBLE_RESOURCE_TYPES: tuple[ResourceType] = (
    ResourceType.PasqalLocal,
    ResourceType.PasqalCloud,
)


class PulserQRMIConnection(RemoteConnection):
    """A connection to Pasqal QRMI resources, to submit Sequences to QPUs."""

    def __init__(self, qrmi: QuantumResource | None = None) -> None:
        self._qrmi = qrmi or self._resolve_single_resource()
        self._current_batch_id = None

        _type: ResourceType = self._qrmi.resource_type()
        if _type not in _COMPATIBLE_RESOURCE_TYPES:
            raise ValueError(
                "PulserQRMIConnection can only be used with 'PasqalLocal' "
                "or 'PasqalCloud' QRMI resources,"
                f" got: '{_type}'"
            )

    # ------------------------------------------------------------------
    # RemoteConnection interface
    # ------------------------------------------------------------------

    def supports_open_batch(self) -> bool:
        """Flag to confirm this class doesn't support open batch creation."""
        return False

    def fetch_available_devices(self) -> dict[str, Device]:
        """Fetches the devices available through this connection."""

        devices = {}
        # Serialized data from the Pasqal QRMI matches the one from
        # the /api/v1/devices/public-specs cloud endpoint.
        devices_str = self._qrmi.target().value
        try:
            data = json.loads(devices_str)
        except JSONDecodeError:
            logger.exception(
                "Failed to deserialize device information: %s", devices_str
            )
            return devices
        for specs in data:
            name = specs["device_type"]
            try:
                dev = deserialize_device(specs["specs"])
            except DeserializeDeviceError:
                logger.exception("Failed to deserialize device: %s", name)
                continue
            devices[name] = dev
        return devices

    def _fetch_result(
        self, batch_id: str, job_ids: list[str] | None
    ) -> Sequence[Results]:
        """Fetches the results of a completed batch."""
        jobs = self._query_job_progress(batch_id)
        selected_job_ids = list(jobs.keys()) if job_ids is None else job_ids
        results: list[Results] = []
        for job_id in selected_job_ids:
            if job_id not in jobs:
                raise RemoteResultsError(
                    f"Job {job_id!r} does not exist in batch {batch_id!r}."
                )
            status, result = jobs[job_id]
            if status in (JobStatus.PENDING, JobStatus.RUNNING):
                raise RemoteResultsError(
                    f"The results are not yet available, job {job_id} status is {status}."
                )
            if result is None:
                raise RemoteResultsError(f"No results found for job {job_id}.")
            results.append(result)
        return tuple(results)

    def _get_batch_status(self, batch_id: str) -> BatchStatus:
        """Gets the status of a batch from its ID."""
        statuses = [
            self._to_job_status(self._qrmi.task_status(job_id))
            for job_id in self._get_job_ids(batch_id)
        ]
        if not statuses:
            raise RuntimeError("A QRMI task returned without a status")
        if all(status == JobStatus.PENDING for status in statuses):
            return BatchStatus.PENDING
        if all(status == JobStatus.CANCELED for status in statuses):
            return BatchStatus.CANCELED
        if all(status == JobStatus.ERROR for status in statuses):
            return BatchStatus.ERROR
        if all(
            status not in (JobStatus.PENDING, JobStatus.RUNNING) for status in statuses
        ):
            return BatchStatus.DONE
        return BatchStatus.RUNNING

    def _query_job_progress(
        self, batch_id: str
    ) -> Mapping[str, tuple[JobStatus, Results | None]]:
        """Fetches the status and results of all the jobs in a batch.

        Unlike `_fetch_result`, this method does not raise an error if some
        jobs in the batch do not have results.

        It returns a dictionary mapping the job ID to its status and results.
        """
        progress: dict[str, tuple[JobStatus, Results | None]] = {}
        for job_id in self._get_job_ids(batch_id):
            status = self._to_job_status(self._qrmi.task_status(job_id))
            result = None
            if status == JobStatus.DONE:
                try:
                    result = self._task_result_to_results(job_id)
                except RemoteResultsError:
                    logger.warning(
                        "Failed to parse QRMI result for job %s", job_id, exc_info=True
                    )
            progress[job_id] = (status, result)
        return progress

    def submit(
        self,
        sequence: pulser.Sequence,
        wait: bool = True,
        open: bool = False,  # pylint: disable=redefined-builtin
        batch_id: str | None = None,
        **kwargs: Any,
    ) -> RemoteResults:
        """Submits the sequence for execution on a remote Pasqal backend."""
        if open or batch_id:
            raise NotImplementedError("Open batches are not implemented in QRMI.")
        sequence = self._add_measurement_to_sequence(sequence)
        # Check that Job Params are correctly defined
        job_params: list[JobParams] = pulser.json.utils.make_json_compatible(
            kwargs.get("job_params", [])
        )

        # Create a new batch by submitting to the targeted qpu.
        # If QRMI exposes device specs for the selected resource, enforce a
        # sequence-device match and validate runs against the target max_runs.
        available_devices = self.fetch_available_devices()

        if available_devices:
            target_device = next(
                (
                    device
                    for device in available_devices.values()
                    if sequence.device.name == device.name
                ),
                None,
            )
            if target_device is None:
                raise ValueError(
                    f"The Sequence's device {sequence.device.name} doesn't match the "
                    "name of a device of any available QPU. Select your device among "
                    "fetch_available_devices() and change your Sequence's device using "
                    "its switch_device method."
                )
            pulser.QPUBackend.validate_job_params(job_params, target_device.max_runs)

        # Submit one QRMI Job per job params
        new_job_ids: list[str] = []
        for params in job_params:
            seq_to_submit = sequence
            if sequence.is_parametrized() or sequence.is_register_mappable():
                variables = params.get("variables", {})
                seq_to_submit = sequence.build(**variables)
            assert not (
                seq_to_submit.is_parametrized() or seq_to_submit.is_register_mappable()
            )
            payload = Payload.PasqalCloud(
                sequence=seq_to_submit.to_abstract_repr(), job_runs=params["runs"]
            )
            task_id = self._qrmi.task_start(payload)
            logger.info("task start: %s", task_id)
            new_job_ids.append(task_id)

        batch_id = self._batch_id_from_job_ids(new_job_ids)
        self._current_batch_id = batch_id

        if wait:
            for job_id in new_job_ids:
                self._wait_job_execution(job_id)

        return RemoteResults(batch_id=batch_id, connection=self, job_ids=new_job_ids)

    def _get_job_ids(self, batch_id: str) -> list[str]:
        """Retrieve the list of Job IDs from the Batch ID"""
        return batch_id.split("|")

    def _close_batch(self, batch_id: str) -> None:
        """Closes a batch using its ID."""
        raise NotImplementedError(  # pragma: no cover
            "Unable to close batch through this remote connection"
        )

    # ------------------------------------------------------------------
    # QRMI-specific public API
    # ------------------------------------------------------------------

    def get_batch_logs(self, batch_id: str | None = None) -> Sequence[str]:
        """Get the logs from the batch through the `qrmi.task_logs` interface."""
        if batch_id is None:
            logger.info("No batch ID provided, fetching logs from last batch")
            batch_id = self._current_batch_id

        job_ids = self._get_job_ids(batch_id)
        logs = []
        for job_id in job_ids:
            try:
                job_logs = self._qrmi.task_logs(job_id)
                logs.append(job_logs)
            except RuntimeError as err:
                logger.warning("Failed to fetch logs for job %s: %s", job_id, err)
        return tuple(logs)

    def cancel_batch_jobs(self, batch_id: str | None = None) -> None:
        """Cancel all jobs in the batch through the `qrmi.task_stop` interface."""
        if batch_id is None:
            logger.info("No batch ID provided, stopping logs from last batch")
            batch_id = self._current_batch_id

        job_ids = self._get_job_ids(batch_id)
        for job_id in job_ids:
            try:
                self._qrmi.task_stop(job_id)
            except RuntimeError as err:
                logger.warning("Failed to stop job %s: %s", job_id, err)

    def get_batch_results(self, batch_id: str | None = None) -> Sequence[Results]:
        """Get the results of every job in the batch, in submission order."""
        if batch_id is None:
            logger.info("No batch ID provided, fetching results from last batch")
            batch_id = self._current_batch_id
        return self._fetch_result(batch_id, None)

    # ------------------------------------------------------------------
    # Internal helpers
    # ------------------------------------------------------------------

    @staticmethod
    def _resolve_single_resource() -> QuantumResource:
        """Return the only accessible QRMI resource in the current job context."""
        resources = QRMIService().resources()
        if len(resources) == 1:
            return resources[0]
        if len(resources) == 0:
            raise RuntimeError(
                "No accessible QRMI resource found. "
                "Specify one explicitly with PulserQRMIConnection(qrmi=...)."
            )
        resource_ids = ", ".join(resource.resource_id() for resource in resources)
        raise ValueError(
            "Multiple QRMI resources are available in this job context: "
            f"{resource_ids}. Specify one explicitly with "
            "PulserQRMIConnection(qrmi=...)."
        )

    @staticmethod
    def _batch_id_from_job_ids(job_ids: list[str]) -> str:
        """Generate the Batch ID from a list of Job IDs."""
        return "|".join(job_ids)

    def _wait_job_execution(self, job_id: str):
        """Waits until job execution is complete"""
        while True:
            status = self._qrmi.task_status(job_id)
            if status in (
                TaskStatus.Completed,
                TaskStatus.Failed,
                TaskStatus.Cancelled,
            ):
                return
            time.sleep(JOB_EXECUTION_POLLING_INTERVAL_S)

    @staticmethod
    def _to_job_status(status: TaskStatus) -> JobStatus:
        return _QRMI_TASK_STATUS_MAP.get(status, JobStatus.ERROR)

    def _task_result_to_results(self, task_id: str) -> Results:
        """Fetch a task result from QRMI and parse it into a pulser.Results object.

        Raises:
            RemoteResultsError: if the payload is not a JSON object, or its
                sequence or counter is missing or malformed.
        """
        raw_result = self._qrmi.task_result(task_id).value
        try:
            parsed_result = json.loads(raw_result)
        except json.JSONDecodeError as err:
            raise RemoteResultsError(
                f"Task {task_id!r} result is not valid JSON: {raw_result!r}."
            ) from err
        if not isinstance(parsed_result, dict):
            raise RemoteResultsError(
                f"Task {task_id!r} result is not a JSON object: {raw_result!r}."
            )

        sequence_repr = parsed_result.get("sequence")
        if not isinstance(sequence_repr, str):
            raise RemoteResultsError(
                f"Task {task_id!r} result has no sequence; the backend may not "
                "support returning it."
            )
        try:
            sequence = pulser.Sequence.from_abstract_repr(sequence_repr)
        # Pulser raises JSON, jsonschema and attribute errors on malformed input.
        except Exception as err:  # pylint: disable=broad-exception-caught
            raise RemoteResultsError(
                f"Task {task_id!r} result has an invalid sequence: {err}"
            ) from err

        counter = parsed_result.get("counter")
        if not isinstance(counter, dict):
            raise RemoteResultsError(
                f"Task {task_id!r} result has no valid counter: {counter!r}."
            )

        return Results.from_final_bitstrings(
            atom_order=sequence.get_register(include_mappable=True).qubit_ids,
            total_duration=sequence.get_duration(),
            final_bitstrings=counter,
        )
