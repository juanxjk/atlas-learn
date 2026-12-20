-- error raises a value; pcall catches it and returns false plus the value.
print(pcall(error, "plain"))
print(pcall(error, "no position", 0))
print(pcall(function() error("with position") end))
print(pcall(function() error("one level up", 2) end))
print(pcall(error))

-- Any value can be an error object.
local ok, err = pcall(error, { code = 404, message = "missing" })
print(ok, type(err), err.code, err.message)

-- Runtime errors from the language and from the library are catchable.
print(pcall(function() local t = nil; return t.x end))
print(pcall(function() return 1 + {} end))
print(pcall(function() return #5 end))
print(pcall(string.rep))
print(pcall(setmetatable, 1, {}))
print(select(2, pcall(function() return ("x"):bad() end)))

-- assert returns its arguments, or raises its message.
print(assert(1 == 1, "never shown"), assert("kept", "msg"))
print(pcall(assert, false, "assertion text"))
print(pcall(assert, nil))
print(select("#", pcall(assert, false, { 1 })))

-- xpcall adds a message handler that sees the error before the stack unwinds.
local function handler(e)
  return "handled: " .. tostring(e)
end
print(xpcall(function() error("bad thing") end, handler))
print(xpcall(function(a, b) return a + b end, handler, 3, 4))

-- Rethrow after cleaning up.
local function risky()
  local ok, e = pcall(function() error("inner", 0) end)
  if not ok then error("outer(" .. e .. ")", 0) end
end
print(pcall(risky))

-- A custom error with a metatable.
local MyError = setmetatable({}, { __call = function(cls, msg)
  return setmetatable({ msg = msg }, cls)
end })
MyError.__index = MyError
MyError.__tostring = function(e) return "MyError: " .. e.msg end
local _, caught = pcall(function() error(MyError("custom")) end)
print(tostring(caught), getmetatable(caught) == MyError)

-- tostring of an error with a number message, and error with a non-string level.
print(pcall(error, 42))
print(select("#", pcall(error)))
