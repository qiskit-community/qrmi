"""Tests for pulser connection integration."""

import json
from unittest.mock import Mock

import pulser
import pytest
from pulser.backend.remote import RemoteResults, RemoteResultsError
from pulser.exceptions.serialization import DeserializeDeviceError
from pulser.backend.results import Results
from qrmi import (
    ResourceType,
    TaskStatus,
    _get_job_env_list,
    get_job_qpu_resources_and_types,
)
from qrmi.pulser.connection import PulserQRMIConnection
import qrmi.pulser.connection as connection_module


class _TaskResult:
    def __init__(self, value):
        """Store raw task result payload."""
        self.value = value


class _FakeQRMI:
    def __init__(self, status: TaskStatus = TaskStatus.Completed):
        """Create a minimal QRMI stub."""
        self._status = status
        self.started: list[str] = []
        self.stopped: list[str] = []

    def task_start(self, _payload):
        """Track submitted payloads and return task id."""
        job_id = f"job-{len(self.started) + 1}"
        self.started.append(job_id)
        return job_id

    def resource_type(self) -> ResourceType:
        """Return a Pasqal resource type"""
        return ResourceType.PasqalCloud

    def task_status(self, _job_id):
        """Return configured task status."""
        return self._status

    def task_logs(self, _job_id):
        """Return logs for a specific job."""
        return ""

    @staticmethod
    def target():
        """Return target payload as abstract device representation."""
        return _TaskResult(
            json.dumps(
                [
                    {
                        "device_type": "DUMMY",
                        "specs": pulser.MockDevice.to_abstract_repr(),
                    }
                ]
            )
        )

    @staticmethod
    def task_result(_job_id):
        """Return a successful Pasqal-style counter payload with its sequence."""
        return _TaskResult(
            json.dumps(
                {"counter": {"0": 3}, "sequence": _build_sequence().to_abstract_repr()}
            )
        )

    def task_stop(self, job_id):
        """Track stopped jobs."""
        self.stopped.append(job_id)


def _build_sequence() -> pulser.Sequence:
    register = pulser.Register.from_coordinates([(0.0, 0.0)], prefix="q")
    sequence = pulser.Sequence(register, pulser.MockDevice)
    sequence.declare_channel("rydberg", "rydberg_global")
    sequence.add(pulser.Pulse.ConstantPulse(100, 1.0, 0.0, 0.0), "rydberg")
    sequence.measure("ground-rydberg")
    return sequence


def _clear_job_qpu_env(monkeypatch) -> None:
    for name in (
        "QRMI_JOB_QPU_RESOURCES",
        "QRMI_JOB_QPU_TYPES",
        "SLURM_JOB_QPU_RESOURCES",
        "SLURM_JOB_QPU_TYPES",
        "QRMI_LIST_DELIMITER",
    ):
        monkeypatch.delenv(name, raising=False)


def test_job_qpu_env_uses_qrmi_names_first(monkeypatch) -> None:
    """Prefer QRMI job QPU env names over Slurm aliases."""
    _clear_job_qpu_env(monkeypatch)
    monkeypatch.setenv("QRMI_JOB_QPU_RESOURCES", "new_qpu")
    monkeypatch.setenv("QRMI_JOB_QPU_TYPES", "pasqal-local")
    monkeypatch.setenv("SLURM_JOB_QPU_RESOURCES", "old_qpu")
    monkeypatch.setenv("SLURM_JOB_QPU_TYPES", "pasqal-cloud")

    assert get_job_qpu_resources_and_types() == (["new_qpu"], ["pasqal-local"])


def test_job_qpu_env_uses_slurm_aliases(monkeypatch) -> None:
    """Use Slurm aliases when QRMI job QPU env names are absent."""
    _clear_job_qpu_env(monkeypatch)
    monkeypatch.setenv("SLURM_JOB_QPU_RESOURCES", "old_qpu")
    monkeypatch.setenv("SLURM_JOB_QPU_TYPES", "pasqal-cloud")

    assert get_job_qpu_resources_and_types() == (["old_qpu"], ["pasqal-cloud"])


def test_job_qpu_env_honors_delimiter(monkeypatch) -> None:
    """Split QRMI job QPU env values with QRMI_LIST_DELIMITER."""
    _clear_job_qpu_env(monkeypatch)
    monkeypatch.setenv("QRMI_LIST_DELIMITER", ":")
    monkeypatch.setenv("QRMI_JOB_QPU_RESOURCES", "qpu1:qpu2")
    monkeypatch.setenv("QRMI_JOB_QPU_TYPES", "pasqal-local:pasqal-cloud")

    assert get_job_qpu_resources_and_types() == (
        ["qpu1", "qpu2"],
        ["pasqal-local", "pasqal-cloud"],
    )


def test_job_qpu_env_raises_when_missing(monkeypatch) -> None:
    """Raise when both QRMI job env and Slurm alias are missing."""
    _clear_job_qpu_env(monkeypatch)

    with pytest.raises(RuntimeError, match="QRMI_JOB_QPU_RESOURCES"):
        _get_job_env_list("QRMI_JOB_QPU_RESOURCES", "SLURM_JOB_QPU_RESOURCES")


def test_supports_open_batch_is_false() -> None:
    """Return False for open batch support."""
    connection = PulserQRMIConnection(qrmi=_FakeQRMI())  # type: ignore[arg-type]
    assert connection.supports_open_batch() is False


def test_init_without_qrmi_uses_single_resource(monkeypatch) -> None:
    """Use the only scheduled QRMI resource when no explicit resource is given."""

    fake_qrmi = _FakeQRMI()

    class _FakeService:
        @staticmethod
        def resources():
            """Return one resource."""
            return [fake_qrmi]

    monkeypatch.setattr("qrmi.pulser.connection.QRMIService", _FakeService)
    connection = PulserQRMIConnection()
    assert connection._qrmi is fake_qrmi


def test_init_without_qrmi_raises_when_no_resource(monkeypatch) -> None:
    """Raise if no accessible resource exists in the current job context."""

    class _FakeService:
        @staticmethod
        def resources():
            """Return no resources."""
            return []

    monkeypatch.setattr("qrmi.pulser.connection.QRMIService", _FakeService)
    with pytest.raises(RuntimeError, match="No accessible QRMI resource found"):
        PulserQRMIConnection()


def test_init_without_qrmi_raises_for_many_resources(monkeypatch) -> None:
    """Raise if multiple resources are scheduled and no explicit one is selected."""

    class _FakeResource(_FakeQRMI):
        def __init__(self, resource_id: str) -> None:
            super().__init__()
            self._resource_id = resource_id

        def resource_id(self) -> str:
            """Return the fake resource id."""
            return self._resource_id

    class _FakeService:
        @staticmethod
        def resources():
            """Return multiple resources."""
            return [_FakeResource("EMU_FREE"), _FakeResource("PASQAL_LOCAL")]

    monkeypatch.setattr("qrmi.pulser.connection.QRMIService", _FakeService)
    with pytest.raises(ValueError, match="Multiple QRMI resources are available"):
        PulserQRMIConnection()


def test_init_with_incompatible_resource_type() -> None:
    """Raise if the connection is initialized with an incompatible resource type."""

    class _FakeResource(_FakeQRMI):
        def __init__(self) -> None:
            super().__init__()

        def resource_type(self) -> ResourceType:
            """Return a non-Pasqal resource type."""
            return ResourceType.IBMQuantumSystem

    with pytest.raises(
        ValueError, match="PulserQRMIConnection can only be used with 'PasqalLocal'"
    ):
        PulserQRMIConnection(_FakeResource())


def test_submit_wait_false_returns_remote_results() -> None:
    """Return a remote-results handler with QRMI task IDs."""
    connection = PulserQRMIConnection(qrmi=_FakeQRMI())  # type: ignore[arg-type]

    remote_results = connection.submit(
        _build_sequence(),
        wait=False,
        job_params=[{"runs": 5}],
    )

    assert remote_results.batch_id == "job-1"
    assert remote_results.job_ids == ["job-1"]
    assert len(remote_results.results) == 1
    assert remote_results.results[0].final_bitstrings == {"0": 3}


def test_submit_wait_true_returns_remote_results() -> None:
    """Return remote-results payloads when wait=True."""
    connection = PulserQRMIConnection(qrmi=_FakeQRMI())  # type: ignore[arg-type]

    remote_results = connection.submit(
        _build_sequence(),
        wait=True,
        job_params=[{"runs": 5}],
    )

    assert remote_results.batch_id == "job-1"
    assert remote_results.job_ids == ["job-1"]
    assert len(remote_results.results) == 1
    assert remote_results.results[0].final_bitstrings == {"0": 3}


def test_submit_open_raises_error() -> None:
    """Raise when attempting to submit an open batch."""
    connection = PulserQRMIConnection(qrmi=_FakeQRMI())  # type: ignore[arg-type]

    with pytest.raises(
        NotImplementedError, match="Open batches are not implemented in QRMI."
    ):
        connection.submit(
            _build_sequence(),
            wait=False,
            job_params=[{"runs": 5}],
            open=True,
        )


def test_submit_batch_id_raises_error() -> None:
    """Raise when attempting to submit an open batch."""
    connection = PulserQRMIConnection(qrmi=_FakeQRMI())  # type: ignore[arg-type]

    with pytest.raises(
        NotImplementedError, match="Open batches are not implemented in QRMI."
    ):
        connection.submit(
            _build_sequence(),
            wait=False,
            job_params=[{"runs": 5}],
            batch_id="batch-1",
        )


def test_submit_raises_when_sequence_device_unavailable(monkeypatch):
    """Test submit raises if the sequence device does not match an available QPU."""
    connection = PulserQRMIConnection(qrmi=_FakeQRMI())

    sequence = Mock()
    sequence.device.name = "SequenceDevice"

    available_device = Mock()
    available_device.name = "DifferentDevice"

    monkeypatch.setattr(
        connection,
        "_add_measurement_to_sequence",
        lambda seq: seq,
    )

    monkeypatch.setattr(
        connection,
        "fetch_available_devices",
        lambda: {"qpu": available_device},
    )

    with pytest.raises(
        ValueError,
        match=r"doesn't match the name of a device",
    ):
        connection.submit(sequence, wait=False)


def test_submit_builds_parametrized_sequence(monkeypatch):
    """Test submit builds parametrized sequences using job parameters."""
    connection = PulserQRMIConnection(qrmi=_FakeQRMI())

    sequence = Mock()
    sequence.is_parametrized.return_value = True
    sequence.is_register_mappable.return_value = False

    built_sequence = Mock()
    built_sequence.is_parametrized.return_value = False
    built_sequence.is_register_mappable.return_value = False
    built_sequence.to_abstract_repr.return_value = "abstract-sequence"

    sequence.build.return_value = built_sequence

    monkeypatch.setattr(
        connection,
        "_add_measurement_to_sequence",
        lambda seq: seq,
    )

    monkeypatch.setattr(
        connection,
        "fetch_available_devices",
        lambda: {},
    )

    monkeypatch.setattr(
        _FakeQRMI,
        "task_start",
        lambda _self, payload: "task-1",
        raising=False,
    )

    monkeypatch.setattr(
        connection,
        "_batch_id_from_job_ids",
        lambda ids: "batch-1",
    )

    monkeypatch.setattr(
        connection,
        "_get_job_ids",
        lambda batch_id: ["task-1"],
    )

    connection.submit(
        sequence,
        wait=False,
        job_params=[
            {
                "runs": 10,
                "variables": {"theta": 0.5},
            }
        ],
    )

    sequence.build.assert_called_once_with(theta=0.5)
    built_sequence.to_abstract_repr.assert_called_once()


def test_remote_results_return_results() -> None:
    """Return results from a completed QRMI task."""
    connection = PulserQRMIConnection(qrmi=_FakeQRMI())  # type: ignore[arg-type]
    remote_results = connection.submit(
        _build_sequence(),
        wait=False,
        job_params=[{"runs": 5}],
    )

    results = remote_results.results

    assert len(results) == 1
    assert isinstance(results[0], Results)
    assert "bitstrings" in results[0].get_result_tags()
    assert results[0].final_bitstrings == {"0": 3}


def test_remote_results_from_previous_session() -> None:
    """Rebuild results from task IDs alone, without submitting in this connection."""
    connection = PulserQRMIConnection(qrmi=_FakeQRMI())  # type: ignore[arg-type]
    remote_results = RemoteResults(
        batch_id="job-1", connection=connection, job_ids=["job-1"]
    )

    results = remote_results.results

    assert results[0].final_bitstrings == {"0": 3}
    assert results[0].atom_order == ("q0",)
    assert results[0].total_duration == _build_sequence().get_duration()


def test_get_batch_results_returns_one_result_per_job() -> None:
    """Fetch results for every job of the batch, defaulting to the last batch."""
    connection = PulserQRMIConnection(qrmi=_FakeQRMI())  # type: ignore[arg-type]
    connection._current_batch_id = "job-1|job-2"

    results = connection.get_batch_results()

    assert [r.final_bitstrings for r in results] == [{"0": 3}, {"0": 3}]


def test_results_skip_payload_without_sequence() -> None:
    """Return no available results when the payload carries no sequence."""

    class _NoSequenceQRMI(_FakeQRMI):
        @staticmethod
        def task_result(_job_id):
            """Return a counter-only payload."""
            return _TaskResult('{"counter":{"0":3}}')

    connection = PulserQRMIConnection(qrmi=_NoSequenceQRMI())  # type: ignore[arg-type]
    remote_results = RemoteResults(batch_id="job-1", connection=connection)

    assert remote_results.get_available_results() == {}


def test_remote_results_raise_when_task_is_running() -> None:
    """Raise when requesting results for non-completed QRMI tasks."""
    connection = PulserQRMIConnection(qrmi=_FakeQRMI(status=TaskStatus.Running))  # type: ignore[arg-type]
    remote_results = connection.submit(
        _build_sequence(),
        wait=False,
        job_params=[{"runs": 5}],
    )

    with pytest.raises(RemoteResultsError):
        _ = remote_results.results


def test_get_available_results_ignores_bad_payload() -> None:
    """Return no available results when completed payload is malformed."""

    class _BadResultQRMI(_FakeQRMI):
        @staticmethod
        def task_result(_job_id):
            """Return malformed payload."""
            return _TaskResult("not-json")

    connection = PulserQRMIConnection(qrmi=_BadResultQRMI())  # type: ignore[arg-type]
    remote_results = connection.submit(
        _build_sequence(),
        wait=False,
        job_params=[{"runs": 5}],
    )

    assert remote_results.get_available_results() == {}


_SEQ = object()  # replaced by a valid serialized sequence


@pytest.mark.parametrize(
    "payload, match",
    [
        ("not-json", "not valid JSON"),
        ([], "not a JSON object"),
        ({"counter": {"0": 3}}, "no sequence"),
        ({"counter": {"0": 3}, "sequence": None}, "no sequence"),
        ({"counter": {"0": 3}, "sequence": "{}"}, "invalid sequence"),
        ({"counter": {"0": 3}, "sequence": "[]"}, "invalid sequence"),
        ({"sequence": _SEQ}, "no valid counter"),
        ({"counter": [3], "sequence": _SEQ}, "no valid counter"),
    ],
)
def test_task_result_rejects_malformed_payload(payload, match) -> None:
    """Raise RemoteResultsError with a clear message for each malformed payload."""
    if isinstance(payload, dict) and payload.get("sequence") is _SEQ:
        payload = {**payload, "sequence": _build_sequence().to_abstract_repr()}
    raw = payload if isinstance(payload, str) else json.dumps(payload)

    class _PayloadQRMI(_FakeQRMI):
        @staticmethod
        def task_result(_job_id):
            """Return the parametrized payload."""
            return _TaskResult(raw)

    connection = PulserQRMIConnection(qrmi=_PayloadQRMI())  # type: ignore[arg-type]

    with pytest.raises(RemoteResultsError, match=match):
        connection._task_result_to_results("job-1")


def test_wrong_device_type() -> None:
    """Test that the QRMI connection raises a TypeError when the device type is not Pasqal."""

    class _BadDeviceTypeQRMI(_FakeQRMI):
        def resource_type(self):
            """Return a non-Pasqal resource."""
            return ResourceType.IBMQuantumSystem

    with pytest.raises(TypeError):
        PulserQRMIConnection(_BadDeviceTypeQRMI)


def test_fetch_available_devices() -> None:
    """Test the parsing from the qrmi.target interface to the Connection.fetch_available_devices method"""

    connection = PulserQRMIConnection(qrmi=_FakeQRMI())  # type: ignore[arg-type]
    devices = connection.fetch_available_devices()
    assert len(devices) == 1
    assert "DUMMY" in devices
    assert isinstance(devices["DUMMY"], pulser.devices.VirtualDevice)


def test_fetch_available_devices_load_json_fail(monkeypatch) -> None:
    """Test method raises a JSONDecodeError when the qrmi.target payload is not valid JSON."""

    connection = PulserQRMIConnection(qrmi=_FakeQRMI())

    monkeypatch.setattr(_FakeQRMI, "target", lambda _self: _TaskResult("not-json"))

    result = connection.fetch_available_devices()

    assert not result


def test_fetch_available_devices_skips_invalid_device(monkeypatch):
    """Test method skips invalid devices when deserialization fails."""
    connection = PulserQRMIConnection(qrmi=_FakeQRMI())

    payload = json.dumps(
        [
            {"device_type": "bad", "specs": {}},
            {"device_type": "good", "specs": {"foo": "bar"}},
        ]
    )

    monkeypatch.setattr(_FakeQRMI, "target", lambda _self: _TaskResult(payload))

    mock_device = Mock(name="device")

    def fake_deserialize(specs):
        if specs == {}:
            raise DeserializeDeviceError("bad device")
        return mock_device

    monkeypatch.setattr(connection_module, "deserialize_device", fake_deserialize)

    devices = connection.fetch_available_devices()

    assert devices == {"good": mock_device}


def test_get_batch_logs_returns_logs(monkeypatch):
    """Test method returns logs for all jobs in the batch."""
    connection = PulserQRMIConnection(qrmi=_FakeQRMI())

    monkeypatch.setattr(
        connection,
        "_get_job_ids",
        lambda batch_id: ["job1", "job2"],
    )

    monkeypatch.setattr(
        _FakeQRMI,
        "task_logs",
        lambda _self, job_id: f"logs-{job_id}",
    )

    logs = connection.get_batch_logs("batch1")

    assert logs == ("logs-job1", "logs-job2")


def test_get_batch_logs_uses_current_batch_id(monkeypatch):
    """Test method uses current batch when no batch id is provided."""
    connection = PulserQRMIConnection(qrmi=_FakeQRMI())
    connection._current_batch_id = "current-batch"

    batch_ids = []

    def fake_get_job_ids(batch_id):
        batch_ids.append(batch_id)
        return []

    monkeypatch.setattr(
        connection,
        "_get_job_ids",
        fake_get_job_ids,
    )

    logs = connection.get_batch_logs()

    assert not logs
    assert batch_ids == ["current-batch"]


def test_get_batch_logs_skips_failed_jobs(monkeypatch):
    """Test method skips jobs that fail to fetch logs."""
    connection = PulserQRMIConnection(qrmi=_FakeQRMI())

    monkeypatch.setattr(
        connection,
        "_get_job_ids",
        lambda batch_id: ["job1", "job2", "job3"],
    )

    def fake_task_logs(_self, job_id):
        if job_id == "job2":
            raise RuntimeError("fetch failed")
        return f"logs-{job_id}"

    monkeypatch.setattr(
        _FakeQRMI,
        "task_logs",
        fake_task_logs,
    )

    logs = connection.get_batch_logs("batch1")

    assert logs == (
        "logs-job1",
        "logs-job3",
    )


def test_get_batch_logs_logs_warning_on_failure(monkeypatch, caplog):
    """Test method logs a warning when fetching logs for a job fails."""
    connection = PulserQRMIConnection(qrmi=_FakeQRMI())

    monkeypatch.setattr(
        connection,
        "_get_job_ids",
        lambda batch_id: ["job1"],
    )

    def fake_task_logs(self, job_id):
        raise RuntimeError("error")

    monkeypatch.setattr(
        _FakeQRMI,
        "task_logs",
        fake_task_logs,
    )

    logs = connection.get_batch_logs("batch1")

    assert not logs
    assert "Failed to fetch logs for job job1" in caplog.text


def test_cancel_batch_jobs_stops_all_jobs(monkeypatch):
    """Test method stops all jobs in the batch."""
    connection = PulserQRMIConnection(qrmi=_FakeQRMI())

    monkeypatch.setattr(
        connection,
        "_get_job_ids",
        lambda batch_id: ["job1", "job2", "job3"],
    )

    stopped_jobs = []

    def fake_task_stop(_self, job_id):
        stopped_jobs.append(job_id)

    monkeypatch.setattr(
        _FakeQRMI,
        "task_stop",
        fake_task_stop,
        raising=False,
    )

    connection.cancel_batch_jobs("batch1")

    assert stopped_jobs == ["job1", "job2", "job3"]


def test_cancel_batch_jobs_uses_current_batch_id(monkeypatch):
    """Test method uses current batch when no batch id is provided."""
    connection = PulserQRMIConnection(qrmi=_FakeQRMI())
    connection._current_batch_id = "current-batch"

    batch_ids = []

    def fake_get_job_ids(batch_id):
        batch_ids.append(batch_id)
        return []

    monkeypatch.setattr(
        connection,
        "_get_job_ids",
        fake_get_job_ids,
    )

    connection.cancel_batch_jobs()

    assert batch_ids == ["current-batch"]


def test_cancel_batch_jobs_continues_after_failure(monkeypatch):
    """Test method continues stopping jobs after a failure."""
    connection = PulserQRMIConnection(qrmi=_FakeQRMI())

    monkeypatch.setattr(
        connection,
        "_get_job_ids",
        lambda batch_id: ["job1", "job2", "job3"],
    )

    stopped_jobs = []

    def fake_task_stop(_self, job_id):
        if job_id == "job2":
            raise RuntimeError("stop failed")

        stopped_jobs.append(job_id)

    monkeypatch.setattr(
        _FakeQRMI,
        "task_stop",
        fake_task_stop,
        raising=False,
    )

    connection.cancel_batch_jobs("batch1")

    assert stopped_jobs == ["job1", "job3"]


def test_cancel_batch_jobs_logs_warning_on_failure(
    monkeypatch,
    caplog,
):
    """Test method logs a warning when stopping a job fails."""
    connection = PulserQRMIConnection(qrmi=_FakeQRMI())

    monkeypatch.setattr(
        connection,
        "_get_job_ids",
        lambda batch_id: ["job1"],
    )

    def fake_task_stop(self, job_id):
        raise RuntimeError("stop failed")

    monkeypatch.setattr(
        _FakeQRMI,
        "task_stop",
        fake_task_stop,
        raising=False,
    )

    connection.cancel_batch_jobs("batch1")

    assert "Failed to stop job job1" in caplog.text


def test_get_batch_status_running_any_job_is_running() -> None:
    """Return BatchStatus.RUNNING when at least one job has RUNNING status, even if others are PENDING or DONE."""

    class _MixedStatusQRMI(_FakeQRMI):
        _statuses = [TaskStatus.Running, TaskStatus.Queued, TaskStatus.Completed]
        _call_count = 0

        def task_status(self, _job_id):
            """Return mixed statuses across jobs."""
            status = self._statuses[self._call_count % len(self._statuses)]
            self._call_count += 1
            return status

    connection = PulserQRMIConnection(qrmi=_MixedStatusQRMI())  # type: ignore[arg-type]
    batch_id = "job-1|job-2|job-3"

    from pulser.backend.remote import BatchStatus

    result = connection._get_batch_status(batch_id)

    assert result == BatchStatus.RUNNING


def test_get_batch_status_running_no_running_pending() -> None:
    """Return BatchStatus.RUNNING when no jobs are RUNNING but at least one job has PENDING status."""

    class _PendingStatusQRMI(_FakeQRMI):
        _statuses = [TaskStatus.Queued, TaskStatus.Completed]
        _call_count = 0

        def task_status(self, _job_id):
            """Return PENDING for first job, DONE for second."""
            status = self._statuses[self._call_count % len(self._statuses)]
            self._call_count += 1
            return status

    connection = PulserQRMIConnection(qrmi=_PendingStatusQRMI())  # type: ignore[arg-type]
    batch_id = "job-1|job-2"

    from pulser.backend.remote import BatchStatus

    result = connection._get_batch_status(batch_id)

    assert result == BatchStatus.RUNNING


def test_batch_status_canceled_all_jobs_are_canceled() -> None:
    """Return BatchStatus.CANCELED when all jobs have CANCELED status."""

    class _CanceledStatusQRMI(_FakeQRMI):
        def task_status(self, _job_id):
            """Return CANCELED for all jobs."""
            return TaskStatus.Cancelled

    connection = PulserQRMIConnection(qrmi=_CanceledStatusQRMI())  # type: ignore[arg-type]
    batch_id = "job-1|job-2|job-3"

    from pulser.backend.remote import BatchStatus

    result = connection._get_batch_status(batch_id)

    assert result == BatchStatus.CANCELED


def test_batch_status_not_canceled_one_job_canceled() -> None:
    """Return BatchStatus.DONE (not CANCELED) when only one job has CANCELED status and others are DONE."""

    class _PartialCanceledStatusQRMI(_FakeQRMI):
        _statuses = [TaskStatus.Cancelled, TaskStatus.Completed, TaskStatus.Completed]
        _call_count = 0

        def task_status(self, _job_id):
            """Return CANCELED for first job, DONE for the rest."""
            status = self._statuses[self._call_count % len(self._statuses)]
            self._call_count += 1
            return status

    connection = PulserQRMIConnection(qrmi=_PartialCanceledStatusQRMI())  # type: ignore[arg-type]
    batch_id = "job-1|job-2|job-3"

    from pulser.backend.remote import BatchStatus

    result = connection._get_batch_status(batch_id)

    assert result != BatchStatus.CANCELED
    assert result == BatchStatus.DONE


def test_batch_status_error_when_all_jobs_error_status() -> None:
    """Return BatchStatus.ERROR when all jobs have ERROR status."""

    class _ErrorStatusQRMI(_FakeQRMI):
        def task_status(self, _job_id):
            """Return ERROR for all jobs."""
            return TaskStatus.Failed

    connection = PulserQRMIConnection(qrmi=_ErrorStatusQRMI())  # type: ignore[arg-type]
    batch_id = "job-1|job-2|job-3"

    from pulser.backend.remote import BatchStatus

    result = connection._get_batch_status(batch_id)

    assert result == BatchStatus.ERROR


def test_batch_status_done_all_jobs_completed() -> None:
    """Return BatchStatus.DONE when all jobs have completed successfully."""

    class _AllCompletedQRMI(_FakeQRMI):
        def task_status(self, _job_id):
            """Return COMPLETED for all jobs."""
            return TaskStatus.Completed

    connection = PulserQRMIConnection(qrmi=_AllCompletedQRMI())  # type: ignore[arg-type]
    batch_id = "job-1|job-2|job-3"

    from pulser.backend.remote import BatchStatus

    result = connection._get_batch_status(batch_id)

    assert result == BatchStatus.DONE


def test_batch_status_running_mix_running_error() -> None:
    """Return BatchStatus.RUNNING when a mix of RUNNING and ERROR statuses exist."""

    class _RunningAndErrorQRMI(_FakeQRMI):
        _statuses = [TaskStatus.Running, TaskStatus.Failed]
        _call_count = 0

        def task_status(self, _job_id):
            """Return alternating RUNNING and ERROR statuses."""
            status = self._statuses[self._call_count % len(self._statuses)]
            self._call_count += 1
            return status

    connection = PulserQRMIConnection(qrmi=_RunningAndErrorQRMI())  # type: ignore[arg-type]
    batch_id = "job-1|job-2"

    from pulser.backend.remote import BatchStatus

    result = connection._get_batch_status(batch_id)

    assert result == BatchStatus.RUNNING


def test_batch_status_done_mix_done_canceled_error() -> None:
    """
    Return BatchStatus.DONE when there is a mix of DONE, CANCELED, and ERROR statuses (not all CANCELED, not all ERROR).
    """

    class _MixedDoneCanceledErrorQRMI(_FakeQRMI):
        _statuses = [TaskStatus.Completed, TaskStatus.Cancelled, TaskStatus.Failed]
        _call_count = 0

        def task_status(self, _job_id):
            """Return DONE, CANCELED, and ERROR for successive jobs."""
            status = self._statuses[self._call_count % len(self._statuses)]
            self._call_count += 1
            return status

    connection = PulserQRMIConnection(qrmi=_MixedDoneCanceledErrorQRMI())  # type: ignore[arg-type]
    batch_id = "job-1|job-2|job-3"

    from pulser.backend.remote import BatchStatus

    result = connection._get_batch_status(batch_id)

    assert result == BatchStatus.DONE


def test_batch_status_running_mix_pending_error() -> None:
    """Return BatchStatus.RUNNING when a mix of PENDING and ERROR statuses exist but none are RUNNING."""

    class _PendingAndErrorQRMI(_FakeQRMI):
        _statuses = [TaskStatus.Queued, TaskStatus.Failed]
        _call_count = 0

        def task_status(self, _job_id):
            """Return alternating PENDING and ERROR statuses."""
            status = self._statuses[self._call_count % len(self._statuses)]
            self._call_count += 1
            return status

    connection = PulserQRMIConnection(qrmi=_PendingAndErrorQRMI())  # type: ignore[arg-type]
    batch_id = "job-1|job-2"

    from pulser.backend.remote import BatchStatus

    result = connection._get_batch_status(batch_id)

    assert result == BatchStatus.RUNNING


def test_batch_status_done_single_job_completed() -> None:
    """Return BatchStatus.DONE when a single job has a DONE status."""

    class _SingleDoneQRMI(_FakeQRMI):
        def task_status(self, _job_id):
            """Return COMPLETED for the single job."""
            return TaskStatus.Completed

    connection = PulserQRMIConnection(qrmi=_SingleDoneQRMI())  # type: ignore[arg-type]
    batch_id = "job-1"

    from pulser.backend.remote import BatchStatus

    result = connection._get_batch_status(batch_id)

    assert result == BatchStatus.DONE
