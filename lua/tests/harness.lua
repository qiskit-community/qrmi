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

-- Minimal, dependency-free test harness shared by the qrmi Lua tests.

local M = {}

local tests = {}

--- Register a test case.
function M.test(name, fn)
    tests[#tests + 1] = { name = name, fn = fn }
end

local function fmt(v)
    if type(v) == "string" then return string.format("%q", v) end
    return tostring(v)
end

function M.assert_eq(actual, expected, msg)
    if actual ~= expected then
        error(string.format("%s: expected %s, got %s",
            msg or "assert_eq", fmt(expected), fmt(actual)), 2)
    end
end

function M.assert_type(v, t, msg)
    if type(v) ~= t then
        error(string.format("%s: expected type %s, got %s (%s)",
            msg or "assert_type", t, type(v), fmt(v)), 2)
    end
end

function M.assert_match(s, pattern, msg)
    if type(s) ~= "string" or not s:find(pattern) then
        error(string.format("%s: %s does not match %q",
            msg or "assert_match", fmt(s), pattern), 2)
    end
end

--- Assert that s contains needle as a plain substring (no pattern magic).
function M.assert_contains(s, needle, msg)
    if type(s) ~= "string" or not s:find(needle, 1, true) then
        error(string.format("%s: %s does not contain %q",
            msg or "assert_contains", fmt(s), needle), 2)
    end
end

--- Assert the Lua (nil, errmsg) failure convention used by every qrmi API.
function M.assert_nil_err(pattern, ok, err)
    M.assert_eq(ok, nil, "first return value on failure")
    M.assert_type(err, "string", "error message")
    if pattern then M.assert_match(err, pattern, "error message") end
end

--- Assert that fn(...) raises a Lua error whose message matches pattern.
function M.assert_raises(pattern, fn, ...)
    local ok, err = pcall(fn, ...)
    if ok then error("expected an error to be raised", 2) end
    if pattern then M.assert_match(tostring(err), pattern, "raised error") end
end

--- Unwrap a (value, err) pair, failing the test with err when value is nil.
function M.check(value, err)
    if value == nil then error(tostring(err), 2) end
    return value
end

--- Prepend a directory containing qrmi.so (e.g. a CMake build dir) to package.cpath.
function M.add_module_dir(dir)
    if dir and dir ~= "" then
        package.cpath = dir .. "/?.so;" .. package.cpath
    end
end

--- Run every registered test, print a report and exit with 0 or 1.
function M.run(title)
    print(string.format("%s (%s)", title, _VERSION))
    local failed = 0
    for _, t in ipairs(tests) do
        local ok, err = pcall(t.fn)
        if ok then
            print("  ok    " .. t.name)
        else
            failed = failed + 1
            print("  FAIL  " .. t.name)
            print("        " .. tostring(err))
        end
    end
    print(string.format("%d passed, %d failed", #tests - failed, failed))
    os.exit(failed == 0 and 0 or 1)
end

return M
