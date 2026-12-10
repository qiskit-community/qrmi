-- luacheck configuration for the Lua binding tests and examples.
-- https://luacheck.readthedocs.io/en/stable/config.html

-- Code must run on every Lua version the binding supports (5.2 - 5.4), so
-- only allow globals that exist in all of them: start from Lua 5.2 and
-- remove what Lua 5.3 and 5.4 dropped. This rejects 5.1-only globals
-- (unpack, setfenv, loadstring, ...) and 5.3+-only ones (utf8, table.move,
-- warn, ...).
std = "lua52"
not_globals = {
    "bit32",
    "math.atan2", "math.cosh", "math.frexp", "math.ldexp",
    "math.pow", "math.sinh", "math.tanh",
}

-- Usage strings in the examples are intentionally long.
max_line_length = false

include_files = {
    "lua/**/*.lua",
    "examples/qrmi/lua/**/*.lua",
}
