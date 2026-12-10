# Pasqal Local QRMI - Examples in Rust

## Prerequisites

* Python 3.11 or 3.12
* [QRMI Rust library](../../../../README.md)
* [Munge](https://dun.github.io/munge/)

## Set environment variables

Because QRMI is an environment variable driven software library, all configuration parameters must be specified in environment variables. The required environment variables are listed below. This example assumes that a `.env` file is available under the current directory.

| Environment variables | Descriptions |
| ---- | ---- |
| `<backend_name>_QRMI_WARDEN_URL` | URL of the QPU middleware (e.g. `http://localhost:4207`). Falls back to the deprecated `<backend_name>_QRMI_URL` if not set. |
| `QRMI_JOB_UID` | ID of the user executing the job. Only required by `acquire()`. |
| `QRMI_JOB_ID` | ID of the job. Only required by `acquire()`. |
| `<backend_name>_QRMI_MUNGE_UID_RESTRICTION` | Optional. Only this UID can decode the munge credentials QRMI mints (typically the UID Warden runs as). |

Where `<backend_name>` is the backend name passed via `--backend` (e.g. `PASQAL_LOCAL`).


## Alternative: create the resource from a config map

Since QRMI v0.25.0, a resource can also be built from an explicit config map
instead of environment variables, via `PasqalLocal::from_config()`:

```rust
use qrmi::pasqal::PasqalLocal;
use std::collections::HashMap;

let config = HashMap::from([
    ("QRMI_WARDEN_URL".to_string(), "http://localhost:4207".to_string()),
    ("QRMI_JOB_UID".to_string(), "1000".to_string()),
    ("QRMI_JOB_ID".to_string(), "1".to_string()),
]);
let qrmi = PasqalLocal::from_config("PASQAL_LOCAL", config)?;
```

See the [0.25.0 migration guide](../../../../docs/migration/0.25.0.md) for
the full set of required/optional keys per resource type.

## Create Pulser Sequence file as input

Given a Pulser sequence `sequence`, we can convert it to a JSON string and write it to a file like this:

```python
serialized_sequence = sequence.to_abstract_repr()

with open("pulser_seq.json", "w") as f:
    f.write(serialized_sequence)
```

## How to build this example

```shell-session
$ cargo clean
$ cargo build --release
```

Munge is loaded dynamically at runtime, so no feature flag is needed. To link `libmunge` at build time instead, add `--features=qrmi/munge` (requires the Munge development package).

## How to run this example
```shell-session
$ ../target/release/qrmi-example-pasqal-local --help
QRMI for Pasqal Local - Example

Usage: qrmi-example-pasqal-local --backend <BACKEND> --input <INPUT>

Options:
  -b, --backend <BACKEND>        backend name (device identifier)
  -i, --input <INPUT>            sequence input file
  -h, --help                     Print help
  -V, --version                  Print version
```
For example,
```shell-session
$ ../target/release/qrmi-example-pasqal-local -b PASQAL_LOCAL -i input.json
```
