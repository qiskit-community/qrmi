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

-- Offline smoke tests for the qrmi Lua module.
--
-- These tests do not talk to any quantum backend. They exercise argument
-- validation, error propagation (nil, err), the config-file API and the
-- resource lifecycle (free / __gc / use-after-free) using resource types
-- that can be constructed without network access.
--
-- Usage:
--   lua tests/test_qrmi.lua [dir-containing-qrmi.so]
--
-- Works with plain PUC-Rio Lua 5.2 - 5.4 and has no external dependencies.

-- Load the shared harness from this script's directory.
local script_dir = (arg and arg[0] or ""):match("^(.*)[/\\]") or "."
package.path = script_dir .. "/?.lua;" .. package.path
local h = require("harness")
h.add_module_dir(arg and arg[1])

local qrmi = require("qrmi")

local test = h.test
local assert_eq, assert_type = h.assert_eq, h.assert_type
local assert_nil_err, assert_raises = h.assert_nil_err, h.assert_raises

local function write_file(path, content)
    local f = assert(io.open(path, "w"))
    f:write(content)
    f:close()
end

-- pasqal-local can be constructed without any network access, so it is used
-- for the lifecycle tests below.
local LOCAL_TYPE = "pasqal-local"
local LOCAL_CONFIG = {
    QRMI_WARDEN_URL = "http://127.0.0.1:1",
    QRMI_JOB_UID = "1000",
    QRMI_JOB_ID = "42",
}

local function new_local_resource(id)
    local r, err = qrmi.new_from_config(id or "TEST_RESOURCE", LOCAL_TYPE, LOCAL_CONFIG)
    assert(r, err)
    return r
end

-- ---------------------------------------------------------------------------
-- Module shape
-- ---------------------------------------------------------------------------
test("module exports the documented functions", function()
    assert_type(qrmi, "table", "require('qrmi')")
    assert_type(qrmi.new, "function", "qrmi.new")
    assert_type(qrmi.new_from_config, "function", "qrmi.new_from_config")
    assert_type(qrmi.load_config, "function", "qrmi.load_config")
end)

test("require returns the same module table twice", function()
    assert_eq(require("qrmi"), qrmi, "second require")
end)

-- ---------------------------------------------------------------------------
-- qrmi.new / qrmi.new_from_config argument validation
-- ---------------------------------------------------------------------------
test("qrmi.new rejects an unknown resource type", function()
    assert_nil_err("unknown resource type 'no%-such%-type'",
        qrmi.new("x", "no-such-type"))
end)

test("qrmi.new raises on non-string arguments", function()
    assert_raises("string expected", qrmi.new, {}, "pasqal-local")
    assert_raises("string expected", qrmi.new, "x", nil)
end)

test("qrmi.new_from_config rejects an unknown resource type", function()
    assert_nil_err("unknown resource type", qrmi.new_from_config("x", "bogus", {}))
end)

test("qrmi.new_from_config requires a table", function()
    assert_raises("table expected", qrmi.new_from_config, "x", LOCAL_TYPE, "nope")
end)

test("qrmi.new_from_config rejects non-string config values", function()
    assert_raises("must be strings",
        qrmi.new_from_config, "x", LOCAL_TYPE, { QRMI_WARDEN_URL = 1 })
end)

test("qrmi.new_from_config reports missing required keys", function()
    assert_nil_err("QRMI_WARDEN_URL", qrmi.new_from_config("x", LOCAL_TYPE, {}))
end)

-- ---------------------------------------------------------------------------
-- qrmi.resource lifecycle
-- ---------------------------------------------------------------------------
test("resource reports its id and type", function()
    local r = new_local_resource("MY_QPU")
    assert_eq(r:id(), "MY_QPU", "resource:id()")
    assert_eq(r:type(), LOCAL_TYPE, "resource:type()")
    r:free()
end)

test("resource:detach() returns nil before acquire", function()
    local r = new_local_resource()
    assert_eq(r:detach(), nil, "detach without token")
    r:free()
end)

test("resource:free() is idempotent", function()
    local r = new_local_resource()
    r:free()
    r:free()
end)

test("methods raise after free", function()
    local r = new_local_resource()
    r:free()
    assert_raises("already freed", r.id, r)
    assert_raises("already freed", r.type, r)
    assert_raises("already freed", r.detach, r)
end)

test("resource methods reject the wrong userdata type", function()
    local r = new_local_resource()
    assert_raises("qrmi.resource expected", r.id, {})
    r:free()
end)

test("garbage collection of unfreed resources does not crash", function()
    for i = 1, 20 do
        new_local_resource("GC_" .. i)
    end
    collectgarbage("collect")
    collectgarbage("collect")
end)

-- ---------------------------------------------------------------------------
-- qrmi.load_config / qrmi.config
-- ---------------------------------------------------------------------------
local CONFIG_JSON = [[
{
  "resources": [
    {
      "name": "test_ibm",
      "type": "ibm-quantum-system",
      "environment": {
        "QRMI_IBM_QS_ENDPOINT": "http://localhost:8080",
        "QRMI_IBM_QS_TIMEOUT_SECONDS": "60"
      },
      "environment_attributes": {
        "QRMI_IBM_QS_IAM_APIKEY": ["credential"]
      }
    },
    {
      "name": "test_pasqal",
      "type": "pasqal-local",
      "is_dynamic": true,
      "environment": {}
    }
  ]
}
]]

local function with_config_file(content, fn)
    local path = os.tmpname()
    write_file(path, content)
    local ok, err = pcall(fn, path)
    os.remove(path)
    if not ok then error(err, 0) end
end

test("qrmi.load_config fails for a missing file", function()
    assert_nil_err("Failed to open", qrmi.load_config("/nonexistent/qrmi_config.json"))
end)

test("qrmi.load_config fails for invalid JSON", function()
    with_config_file("{ this is not json", function(path)
        assert_nil_err(nil, qrmi.load_config(path))
    end)
end)

test("config:resource_def returns the parsed definition", function()
    with_config_file(CONFIG_JSON, function(path)
        local config = assert(qrmi.load_config(path))

        local def = assert(config:resource_def("test_ibm"))
        assert_eq(def.name, "test_ibm", "def.name")
        assert_eq(def.type, "ibm-quantum-system", "def.type")
        assert_eq(def.is_dynamic, false, "def.is_dynamic default")
        assert_type(def.environments, "table", "def.environments")
        assert_eq(def.environments.QRMI_IBM_QS_ENDPOINT, "http://localhost:8080", "env endpoint")
        assert_eq(def.environments.QRMI_IBM_QS_TIMEOUT_SECONDS, "60", "env timeout")

        local def2 = assert(config:resource_def("test_pasqal"))
        assert_eq(def2.type, "pasqal-local", "def2.type")
        assert_eq(def2.is_dynamic, true, "def2.is_dynamic")
        assert_eq(next(def2.environments), nil, "def2.environments is empty")

        config:free()
    end)
end)

test("config:env_has_attribute reads environment_attributes", function()
    with_config_file(CONFIG_JSON, function(path)
        local config = assert(qrmi.load_config(path))
        assert_eq(config:env_has_attribute("test_ibm", "QRMI_IBM_QS_IAM_APIKEY", "credential"), true, "apikey")
        assert_eq(config:env_has_attribute("test_ibm", "QRMI_IBM_QS_ENDPOINT", "credential"), false, "endpoint")
        assert_eq(config:env_has_attribute("test_pasqal", "QRMI_IBM_QS_IAM_APIKEY", "credential"), false, "no block")
        assert_eq(config:env_has_attribute("unknown", "QRMI_IBM_QS_IAM_APIKEY", "credential"), false, "unknown resource")
        config:free()
    end)
end)

test("config:resource_def fails for an unknown resource", function()
    with_config_file(CONFIG_JSON, function(path)
        local config = assert(qrmi.load_config(path))
        assert_nil_err(nil, config:resource_def("does_not_exist"))
        config:free()
    end)
end)

test("config:free() is idempotent and blocks further use", function()
    with_config_file(CONFIG_JSON, function(path)
        local config = assert(qrmi.load_config(path))
        config:free()
        config:free()
        assert_raises("already freed", config.resource_def, config, "test_ibm")
    end)
end)

h.run("qrmi Lua tests")
