# qrmi Lua API Reference

Generated from the Doxygen comments in `lua_qrmi.c`. This summarizes the
full API exposed by the module loaded via `require("qrmi")`, from a Lua
consumer's point of view (for C-level implementation details, see
`lua_qrmi.c` itself).

The module provides two independent object types:

- **`qrmi.resource`** — a handle to a single quantum resource (created via `qrmi.new()`)
- **`qrmi.config`** — a handle to a `qrmi_config.json` config file (created via `qrmi.load_config()`)
  Completely independent lifecycle from `qrmi.resource`.

Every method follows the same two-value error pattern on failure:
`(value, ...)` on success, `(nil, errmsg)` on failure (the same convention
Lua's `io.open` and similar functions use).

---

## Module functions

### `qrmi.new(resource_id, resource_type)`

Creates a quantum resource handle.

| Argument | Type | Description |
|---|---|---|
| `resource_id` | string | e.g. `"ibm_kingston"` |
| `resource_type` | string | Canonical name from `qrmi_config_resource_type_to_str()`. One of the values below |

Valid values for `resource_type`:
`ibm-quantum-system` / `ibm-quantum-compute-service` / `pasqal-cloud` / `pasqal-local` / `alice-bob-felis` / `iqm-server`

**Returns:** on success, `resource` (a `qrmi.resource`); on failure, `nil, err`

```lua
local resource, err = qrmi.new("ibm_kingston", "ibm-quantum-compute-service")
```

### `qrmi.new_from_config(resource_id, resource_type, config)`

Creates a quantum resource handle from an explicit config map, instead of
process environment variables.

| Argument | Type | Description |
|---|---|---|
| `resource_id` | string | e.g. `"ibm_kingston"` |
| `resource_type` | string | Same values accepted by `qrmi.new()` |
| `config` | table | string -> string config map. Required/optional keys are specific to each resource type -- the same names as the environment variables, minus the `{resource_id}_` prefix (see the QRMI Rust crate's `from_config()` doc comments, e.g. `QRMI_WARDEN_URL`, `QRMI_IBM_QCS_SESSION_ID`, ...) |

**Returns:** on success, `resource` (a `qrmi.resource`); on failure, `nil, err`

```lua
local resource, err = qrmi.new_from_config("PASQAL_LOCAL", "pasqal-local", {
    QRMI_WARDEN_URL = "...",
    QRMI_JOB_UID = "...",
    QRMI_JOB_ID = "...",
})
```

### `qrmi.load_config(filename)`

Loads a `qrmi_config.json` file. Entirely independent from `qrmi.resource`.

**Returns:** on success, `config` (a `qrmi.config`); on failure, `nil, err`

```lua
local config, err = qrmi.load_config("/etc/slurm/qrmi_config.json")
```

---

## `qrmi.resource` methods

### `resource:is_accessible()`

> **Deprecated:** use [`resource:status()`](#resourcestatus) instead
> (check the returned table's `is_accessible` field). Kept for backward
> compatibility.

Checks whether the device is reachable.

**Returns:** on success, `accessible` (boolean); on failure, `nil, err`

### `resource:status()`

Fetches detailed status information as a single Lua table (combines
`qrmi_resource_status` with its field accessors —
`qrmi_resource_status_code`, `qrmi_resource_status_reason`,
`qrmi_resource_status_healthy`, `qrmi_resource_status_pending_job_count`,
`qrmi_resource_status_capacity`, `qrmi_resource_status_is_accessible` —
into a single call). Fields the vendor does not report are `nil` rather
than an error.

**Returns:** on success, `status` (table); on failure, `nil, err`

Structure of `status`:
```lua
{
    status = "online",            -- "online" / "offline" / "paused"
    status_reason = nil,          -- string or nil; vendor-specific (e.g. "maintenance")
    healthy = nil,                -- boolean or nil; nil if the vendor doesn't report it
    busy = nil,                   -- boolean or nil; nil if the vendor doesn't resport it
    pending_job_count = nil,      -- integer or nil; nil if the vendor doesn't report it
    capacity = nil,               -- table or nil; nil if the vendor doesn't report it
    -- capacity, when present:
    -- { available_slots = 2, max_slots = 4 }
}
```

```lua
local status, err = resource:status()
if not status then
    print("status failed:", err)
else
    print(status.status, status.is_accessible)
    if status.capacity then
        print(status.capacity.available_slots, status.capacity.max_slots)
    end
end
```

### `resource:id()`

Fetches the resource's identifier (the same `resource_id` passed to `qrmi.new()`).

**Returns:** on success, `id` (string); on failure, `nil, err`

### `resource:type()`

Fetches the resource's type. Returns the canonical hyphenated string (the
same form accepted by `qrmi.new()`) rather than the raw enum value.

**Returns:** on success, `type` (string, e.g. `"ibm-quantum-system"`); on failure, `nil, err`

### `resource:acquire()`

Acquires exclusive access to the resource. The returned token is also
cached internally, so a later `release()` call with no arguments, `free()`,
or the `__gc` finalizer, can release it automatically. Call `detach()` to
keep the token beyond this handle instead.

If a token from an earlier, unreleased `acquire()` is still held, it is
properly released via `qrmi_resource_release()` before acquiring a new one.

**Returns:** on success, `token` (string); on failure, `nil, err`

```lua
local token, err = resource:acquire()
```

### `resource:release([token])`

Releases a previously acquired resource. If `token` is omitted, the token
cached from the last `acquire()` call is used automatically.

**Returns:** on success, `ok` (boolean, always true); on failure, `nil, err`

```lua
resource:release()          -- uses the cached token automatically
resource:release(token)     -- explicit token
```

### `resource:detach()`

Forgets the cached token without releasing it. After this call, `release()`
with no arguments, `free()` and the `__gc` finalizer no longer release that
token; the caller owns its release, e.g. with `release(token)` on this or
another handle.

Use this to keep an acquired resource beyond the lifetime of this handle,
for example when the Lua state is closed before the resource is released,
or when the token is handed to another process.

Unlike the other methods, `detach()` does not call the QRMI C API and never
returns `nil, err`.

**Returns:** the detached `token` (string), or `nil` if no token was cached.
Raises a Lua error if the resource was already `free()`d.

```lua
local token = resource:acquire()
resource:detach()     -- token is no longer released automatically
resource:free()       -- frees the handle only
-- later, possibly from another handle:
local ok, err = other:release(token)
```

### `resource:task_start(payload)`

Starts a task. `payload` is a Lua table mirroring the C API's `QrmiPayload`
tagged union: the table's single key names the payload variant, and its
value is a sub-table holding that variant's fields. Four variants are
currently supported:

**Qiskit Primitive (IBM)**
```lua
resource:task_start({
    qiskit_primitive = {
        program_id = "estimator",   -- "estimator" or "sampler"
        input = json_str,           -- Qiskit Primitive input (JSON string)
    }
})
```

**IQM Server**
```lua
resource:task_start({
    iqm_server = {
        iqmjson = json_str,          -- IQM JSON request body
        job_type = "circuit",        -- "circuit" / "run" / "sweep"
        use_timeslot = false,        -- optional, defaults to false
        tag = "my-job",              -- optional, may be nil
    }
})
```

**Pasqal Cloud or Pasqal Local** (both use the same `pasqal_cloud` key,
since qrmi.h has only one `QRMI_PAYLOAD_PASQAL_CLOUD` tag)
```lua
resource:task_start({
    pasqal_cloud = {
        sequence = pulser_sequence_str,  -- Pulser sequence
        job_runs = 100,                  -- number of runs
    }
})
```

**Alice & Bob Felis**
```lua
resource:task_start({
    alice_bob_felis = {
        human_qir = qir_str,          -- human-readable QIR input
        input_params = json_str,      -- input parameters (JSON format)
    }
})
```

**Returns:** on success, `task_id` (string); on failure, `nil, err`

### `resource:task_status(task_id)`

Fetches a task's current status.

**Returns:** on success, `status` (string: `"queued"` / `"running"` / `"completed"` / `"failed"` / `"cancelled"`); on failure, `nil, err`

Recommended usage (poll until a terminal status is reached):
```lua
local terminal = { completed = true, failed = true, cancelled = true }
local status = resource:task_status(task_id)
while status and not terminal[status] do
    os.execute("sleep 1")
    status = resource:task_status(task_id)
end
```

### `resource:task_result(task_id)`

Fetches a completed task's result.

**Returns:** on success, `result_json` (string); on failure, `nil, err`

### `resource:task_logs(task_id)`

Fetches a task's log messages.

**Returns:** on success, `logs` (string); on failure, `nil, err`

### `resource:task_stop(task_id)`

Stops a running task.

**Returns:** on success, `ok` (boolean, always true); on failure, `nil, err`

### `resource:metadata()`

Fetches the resource's metadata as a Lua table (combines
`qrmi_resource_metadata` + `qrmi_resource_metadata_keys` +
`qrmi_resource_metadata_value` into a single call).

**Returns:** on success, `metadata` (table, string → string); on failure, `nil, err`

```lua
local meta = resource:metadata()
print(meta.backend_name, meta.n_qubits)
```

### `resource:target()`

Fetches the device's target information.

**Returns:** on success, `target_json` (string); on failure, `nil, err`

### `resource:free()`

Explicitly releases and frees the resource (auto-releases first if still
acquired and not `detach()`ed). Also happens automatically via `__gc` if not
called explicitly, but calling it explicitly is recommended.

**Returns:** nothing

---

## `qrmi.config` methods

Independent from `qrmi.resource`.

### `config:resource_def(resource_id)`

Looks up a resource's definition in the config file.

**Returns:** on success, `def` (table); on failure, `nil, err`

Structure of `def`:
```lua
{
    name = "ibm_kingston",
    type = "ibm-quantum-compute-service",
    is_dynamic = false,
    environments = {
        QRMI_IBM_QCS_ENDPOINT = "...",
        QRMI_IBM_QCS_IAM_ENDPOINT = "...",
    },
}
```

### `config:env_has_attribute(resource_id, key, name)`

Returns whether an environment variable of a resource has the attribute `name`
in the `environment_attributes` block of the config file:

```json
"environment_attributes": { "QRMI_IBM_QCS_IAM_APIKEY": ["credential"] }
```

`key` is the variable name without the `{resource_id}_` prefix.

**Returns:** `true` or `false`. `false` also if the resource is not defined.

```lua
if config:env_has_attribute("ibm_kingston", "QRMI_IBM_QCS_IAM_APIKEY", "credential") then
    -- do not log the value
end
```

This method does not exist in older QRMI versions. Code that must also run
with them can check for the method first; `config.env_has_attribute` is `nil`
when it is not available:

```lua
local function env_has_attribute(config, resource_id, key, name)
    if config.env_has_attribute == nil then
        return false  -- older QRMI
    end
    return config:env_has_attribute(resource_id, key, name)
end
```

### `config:free()`

Explicitly frees the config. Also auto-frees via `__gc`.

**Returns:** nothing

---

## Common error-handling pattern

Every method returns `(nil, errmsg)` on failure:

```lua
local val, err = resource:some_method()
if not val then
    print("failed:", err)
end
```

Calling a method on a `resource` or `config` that has already been `free()`d
raises a **Lua error** (via `error()`) rather than returning the usual
value pair:

```lua
local ok, err = pcall(function() resource:status() end)
-- ok = false, err = "qrmi resource already freed"
```

---

## Not yet implemented (room for extension)

- `QrmiResourceProvider` / `qrmi_provider_new()` — resource discovery / least-busy selection
- Redirecting logs to Lua via `qrmi_log_callback_set()`
