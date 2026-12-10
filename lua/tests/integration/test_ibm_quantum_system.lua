--
-- This code is part of Qiskit.
--
-- (C) Copyright IBM 2026
--
-- This code is licensed under the Apache License, Version 2.0. You may
-- obtain a copy of this license in the LICENSE.txt file in the root directory
-- of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
--
-- Any modifications or derivative works of this code must retain this
-- copyright notice, and modified files need to carry a notice indicating
-- that they have been altered from the originals.

-- End-to-end tests of the qrmi Lua module for IBM Quantum System against
-- Simulated Quantum Resource (https://github.com/qrmi-community/simulated_quantum_resource).
--
-- Mirrors python/tests/integration/test_ibm_quantum_system.py. Requires a
-- running simulator and the fake_lagos_QRMI_IBM_QS_* and
-- fake_lagos_QRMI_JOB_TIMEOUT_SECONDS environment variables (see e2e.yml).
--
-- Usage:
--   lua tests/integration/test_ibm_quantum_system.lua [dir-containing-qrmi.so]

local script_dir = (arg and arg[0] or ""):match("^(.*)[/\\]") or "."
package.path = script_dir .. "/../?.lua;" .. package.path
local h = require("harness")
h.add_module_dir(arg and arg[1])

local qrmi = require("qrmi")

local test, check = h.test, h.check
local assert_eq, assert_type = h.assert_eq, h.assert_type
local assert_match, assert_contains = h.assert_match, h.assert_contains

local RESOURCE = "fake_lagos"
local RESOURCE_TYPE = "ibm-quantum-system"
local SHOTS = 1024
local POLL_TIMEOUT_SECONDS = 180

local TERMINAL = { completed = true, failed = true, cancelled = true }

-- Bell circuit written directly in fake_lagos' ISA (rz, sx, cx; qubits 0-1
-- are coupled), so no transpiler is needed on the Lua side. H = rz(pi/2) sx rz(pi/2).
local BELL_QASM = table.concat({
    'OPENQASM 3.0;',
    'include "stdgates.inc";',
    'bit[2] c;',
    'rz(pi/2) $0;',
    'sx $0;',
    'rz(pi/2) $0;',
    'cx $0, $1;',
    'c[0] = measure $0;',
    'c[1] = measure $1;',
}, ' ')

-- `h` is not a native fake_lagos gate, so this circuit is rejected by the backend.
local NON_ISA_QASM =
    'OPENQASM 3.0; include "stdgates.inc"; bit[1] c; h $0; c[0] = measure $0;'

local function json_string(s)
    return '"' .. s:gsub('[%c"\\]', function(ch)
        return string.format("\\u%04x", ch:byte())
    end) .. '"'
end

-- SamplerV2 input with one pub: [circuit, parameter values, shots].
local function sampler_input(qasm, shots)
    return string.format(
        '{"pubs": [[%s, null, %d]], "version": 2, "support_qiskit": false}',
        json_string(qasm), shots)
end

local function sleep(seconds)
    os.execute("sleep " .. tonumber(seconds))
end

local function wait_for_task(resource, task_id)
    local status, err
    for _ = 1, POLL_TIMEOUT_SECONDS do
        status, err = resource:task_status(task_id)
        if status == nil then error("task_status failed: " .. tostring(err), 2) end
        if TERMINAL[status] then return status end
        sleep(1)
    end
    error(string.format("task %s still %s after %ds", task_id, status, POLL_TIMEOUT_SECONDS), 2)
end

-- Start a SamplerV2 task, wait for it to finish and pass (task_id, status) to
-- fn. The task is always stopped afterwards: on IBM Quantum System this
-- deletes the job, which frees its execution lane (the simulator allows 5
-- jobs per backend, finished or not, and answers 429 beyond that).
local function with_sampler_task(resource, qasm, fn)
    local task_id = check(resource:task_start({
        qiskit_primitive = { program_id = "sampler", input = sampler_input(qasm, SHOTS) },
    }))
    assert_type(task_id, "string", "task id")
    local ok, err = pcall(function()
        fn(task_id, wait_for_task(resource, task_id))
    end)
    local stopped, stop_err = resource:task_stop(task_id)
    if not ok then error(err, 0) end
    assert_eq(stopped, true, "task_stop: " .. tostring(stop_err))
end

-- Collect the hex-encoded samples of classical register "c" from a
-- support_qiskit=false SamplerV2 result.
local function count_samples(result_json)
    local register = result_json:match('"c"%s*:%s*{%s*"samples"%s*:%s*(%b[])')
    assert(register, "no samples for register c in result: " .. result_json:sub(1, 200))
    local counts, total = {}, 0
    for sample in register:gmatch('"(0x%x+)"') do
        counts[sample] = (counts[sample] or 0) + 1
        total = total + 1
    end
    return counts, total
end

-- One resource shared by the tests, like the module-scoped Python fixture.
local resource = check(qrmi.new(RESOURCE, RESOURCE_TYPE))

-- ---------------------------------------------------------------------------

test("resource reports id and type", function()
    assert_eq(resource:id(), RESOURCE, "id")
    assert_eq(resource:type(), RESOURCE_TYPE, "type")
end)

test("status reports the backend as online", function()
    local status = check(resource:status())
    assert_eq(status.status, "online", "status.status")
end)

test("metadata contains the backend name", function()
    local metadata = check(resource:metadata())
    assert_eq(metadata.backend_name, RESOURCE, "metadata.backend_name")
end)

test("target returns the backend configuration as JSON", function()
    local target = check(resource:target())
    assert_match(target, "^%s*{", "target JSON")
    assert_match(target, RESOURCE, "target mentions the backend")
end)

test("acquire and release", function()
    local token = check(resource:acquire())
    assert_type(token, "string", "acquisition token")
    assert(#token > 0, "empty acquisition token")
    assert_eq(check(resource:release()), true, "release")
end)

test("sampler runs a Bell circuit and returns results and logs", function()
    with_sampler_task(resource, BELL_QASM, function(task_id, status)
        if status ~= "completed" then
            error("task " .. status .. ": " .. tostring(resource:task_logs(task_id)))
        end

        local counts, total = count_samples(check(resource:task_result(task_id)))
        assert_eq(total, SHOTS, "number of samples")
        -- fake_lagos is noisy (~25% of shots land on 01/10), but a Bell pair
        -- must still be dominated by correlated outcomes.
        local correlated = (counts["0x0"] or 0) + (counts["0x3"] or 0)
        assert(correlated > 0.6 * SHOTS,
            string.format("expected mostly 00/11, got %d/%d correlated", correlated, SHOTS))

        local logs = check(resource:task_logs(task_id))
        assert_contains(logs, task_id, "logs mention the task id")
    end)
end)

test("a circuit outside the backend ISA fails with logs", function()
    with_sampler_task(resource, NON_ISA_QASM, function(task_id, status)
        assert_eq(status, "failed", "task status")
        assert_contains(check(resource:task_logs(task_id)), "unknown instruction", "failure logs")
    end)
end)

test("new_from_config builds the same resource from a Lua table", function()
    local prefix = RESOURCE .. "_"
    local keys = {
        "QRMI_IBM_QS_ENDPOINT", "QRMI_IBM_QS_IAM_ENDPOINT", "QRMI_IBM_QS_IAM_APIKEY",
        "QRMI_IBM_QS_SERVICE_CRN", "QRMI_IBM_QS_AWS_ACCESS_KEY_ID",
        "QRMI_IBM_QS_AWS_SECRET_ACCESS_KEY", "QRMI_IBM_QS_S3_ENDPOINT",
        "QRMI_IBM_QS_S3_BUCKET", "QRMI_IBM_QS_S3_REGION",
    }
    local config = {}
    for _, key in ipairs(keys) do
        config[key] = assert(os.getenv(prefix .. key), prefix .. key .. " is not set")
    end
    -- For IBM Quantum System the resource id is also the backend name.
    local r = check(qrmi.new_from_config(RESOURCE, RESOURCE_TYPE, config))
    assert_eq(check(r:status()).status, "online", "status.status")
    r:free()
end)

h.run("qrmi Lua e2e: IBM Quantum System")
