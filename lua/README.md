# QRMI Lua Module

A Lua binding for the QRMI C API. Implemented using the Lua C API approach for standard Lua ([PUC-Rio Lua](https://www.lua.org/)).


## Prerequisites

* Standard Lua (PUC-Rio Lua 5.2-5.4)
* [QRMI Standalone C library & header](../README.md#standalone-c-library)

## Installation of Lua

### RHEL / Clone OS (Rocky Linux, AlmaLinux)

For Rocky Linux 9 and AlmaLinux 8, you need to enable the additional repository (CRB or PowerTools) to install the development packages (`-devel`).

#### Rocky Linux 9
```bash
sudo dnf config-manager --set-enabled crb
sudo dnf install lua lua-devel
```

#### AlmaLinux 8
```bash
sudo dnf config-manager --set-enabled powertools
sudo dnf install lua lua-devel
```

### Debian / Ubuntu

On Debian and Ubuntu, development packages use the `-dev` suffix instead of `-devel`. You can specify the Lua version (e.g., `5.4`) during installation.

```bash
sudo apt update
sudo apt install lua5.4 liblua5.4-dev
```
> [!NOTE]
> You can replace `5.4` with other versions like `5.3` or `5.2` depending on your requirements.

## Building

Assuming the `qrmi.h` and `libqrmi.so` live in the same directory
(`<QRMI_ROOT>`, e.g. `/path/to/qrmi`):

```bash
gcc -shared -fPIC -O2 $(pkg-config --cflags lua5.4) \
    -I/path/to/qrmi \
    -o qrmi.so lua_qrmi.c \
    -L/path/to/qrmi -lqrmi \
    $(pkg-config --libs lua5.4) \
    -Wl,-rpath,/path/to/qrmi
```

- `-I/path/to/qrmi` — lets the compiler find `qrmi.h`
- `-L/path/to/qrmi -lqrmi` — links against `libqrmi.so`
- `-Wl,-rpath,/path/to/qrmi` — bakes that directory into `qrmi.so`'s RUNPATH, so `LD_LIBRARY_PATH` doesn't need to be set at runtime (verify with `readelf -d qrmi.so`)

## Building with CMake

A `CMakeLists.txt` is included. It always links against the `libqrmi.so`.

Expected layout (header and library in the same directory):
```
<QRMI_ROOT>/qrmi.h
<QRMI_ROOT>/libqrmi.so
```

```bash
mkdir build && cd build
cmake -DQRMI_ROOT=/path/to/qrmi/install ..
cmake --build .
```

To specify paths individually:
```bash
cmake -DQRMI_INCLUDE_DIR=/path/to/include -DQRMI_LIBRARY=/path/to/libqrmi.so ..
```

The directory containing `libqrmi.so` is automatically baked into the built
artifact's RUNPATH, so there's no need to set `LD_LIBRARY_PATH` at runtime
(verifiable with `readelf -d qrmi.so`).

If several Lua versions are installed, pin the one to build against with
`LUA_PKG_NAMES` (a pkg-config module name, or a list tried in order):
```bash
cmake -DQRMI_ROOT=/path/to/qrmi/install -DLUA_PKG_NAMES=lua5.2 ..
```


## Testing

`tests/test_qrmi.lua` contains offline tests (no quantum backend or network
access needed) covering argument validation, the `(nil, err)` convention, the
config-file API and the resource lifecycle. It has no dependencies beyond Lua
itself. Pass the directory containing the built `qrmi.so`:

```bash
lua5.4 tests/test_qrmi.lua build
```

`tests/integration/` holds end-to-end tests that drive a real QRMI backend.
`test_ibm_quantum_system.lua` runs against
[Simulated Quantum Resource](https://github.com/qrmi-community/simulated_quantum_resource)
(the same setup as the Python e2e tests; see the `lua-ibm-quantum-system` job in
[e2e.yml](../.github/workflows/e2e.yml) for the services and environment
variables it needs):

```bash
lua5.4 tests/integration/test_ibm_quantum_system.lua build
```

Lua sources (tests and [examples](../examples/qrmi/lua)) are linted with
[luacheck](https://github.com/lunarmodules/luacheck), configured in the
repository's `.luacheckrc`. From the repository root:

```bash
luacheck .
```

The [`lua` GitHub Actions workflow](../.github/workflows/lua.yml) runs luacheck,
cppcheck, and the build and tests on Lua 5.2, 5.3 and 5.4 (plus a valgrind
memcheck on 5.4) for every pull request.


## Design notes

1. **Converting QrmiReturnCode into Lua's (value, err) pattern**
   Every real API call returns a `QrmiReturnCode`, so on failure `qrmi_get_last_error()`
   is called to fetch a detailed message, returned to Lua as `(nil, errmsg)`.
   On success, the out-parameter's value is pushed directly.

2. **String ownership management**
   Any `char*` heap-allocated on the Rust side (via cbindgen) is freed with `qrmi_string_free()`.
   This implementation frees it immediately after copying it into Lua (`lua_pushstring`), so nothing leaks.

3. **Resource lifecycle and GC**
   `QrmiQuantumResource*` is an opaque pointer. The userdata holds exactly one,
   and the `__gc` metamethod ensures it's automatically `release`d and `free`d
   even if the caller forgets to do so explicitly. `resource:detach()` opts a
   token out of this automatic release, so it can outlive the handle.


## Not yet implemented (room for extension)

- `QrmiResourceProvider` / `qrmi_provider_new()` — resource discovery / least-busy selection
- Redirecting logs to Lua via `qrmi_log_callback_set()`


## API Reference

[API Reference](./API_REFERENCE.md)

## API example

[This directory](../examples/qrmi/lua) contains API examples.
