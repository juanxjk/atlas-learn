local Vec = {}
Vec.__index = Vec
local function vec(x, y) return setmetatable({ x = x, y = y }, Vec) end

Vec.__add = function(a, b) return vec(a.x + b.x, a.y + b.y) end
Vec.__unm = function(a) return vec(-a.x, -a.y) end
Vec.__eq = function(a, b) return a.x == b.x and a.y == b.y end
Vec.__lt = function(a, b) return a.x < b.x end
Vec.__le = function(a, b) return a.x <= b.x end
Vec.__tostring = function(a) return "(" .. a.x .. ", " .. a.y .. ")" end
Vec.__len = function(a) return 2 end
Vec.__concat = function(a, b) return tostring(a) .. tostring(b) end
Vec.__call = function(a, k) return a[k] end
Vec.__idiv = function(a, n) return vec(a.x // n, a.y // n) end
Vec.__band = function(a, b) return vec(a.x & b.x, a.y & b.y) end

local a, b = vec(1, 2), vec(7, 9)
print(tostring(a + b), tostring(-a), a == vec(1, 2), a ~= b)
print(a < b, a <= b, a > b, #a, a .. b, a("y"))
print(tostring(b // 2), tostring(b & vec(3, 3)))

-- __index as a table (defaults) and as a function (computed).
local defaults = setmetatable({}, { __index = { color = "red", size = 1 } })
defaults.size = 5
print(defaults.color, defaults.size, rawget(defaults, "color"))
local squares = setmetatable({}, { __index = function(t, k) return k * k end })
print(squares[4], squares[12])

-- __newindex intercepts writes to missing keys; a read-only table refuses all writes.
local log = {}
local watched = setmetatable({}, { __newindex = function(t, k, v)
  log[#log + 1] = k
  rawset(t, k, v)
end })
watched.a = 1; watched.b = 2; watched.a = 3
print(table.concat(log, ","), watched.a)

local function readonly(t)
  return setmetatable({}, {
    __index = t,
    __newindex = function() error("table is read-only", 2) end,
    __len = function() return #t end,
    __pairs = function() return next, t, nil end,
  })
end
local days = readonly({ "mon", "tue" })
print(#days, days[2], pcall(function() days[3] = "wed" end))
for k, v in pairs(days) do print("pairs", k, v) end

-- __metatable protects the metatable itself.
local locked = setmetatable({}, { __metatable = "locked" })
print(getmetatable(locked), pcall(setmetatable, locked, {}))
print(getmetatable("abc").__index == string)
