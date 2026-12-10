-- luacheck configuration for the Lua binding tests and examples.
-- https://luacheck.readthedocs.io/en/stable/config.html

-- Code must stay compatible with every Lua version the binding supports.
std = "max"

-- Usage strings in the examples are intentionally long.
max_line_length = false

include_files = {
    "lua/**/*.lua",
    "examples/qrmi/lua/**/*.lua",
}
