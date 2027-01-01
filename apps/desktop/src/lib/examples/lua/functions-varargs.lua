-- Closures keep their variables alive.
local function counter(start)
  local n = start
  return function() n = n + 1; return n end
end
local c1, c2 = counter(0), counter(100)
print(c1(), c1(), c2(), c1())

-- Two closures can share one upvalue.
local function account(balance)
  local function deposit(x) balance = balance + x end
  local function read() return balance end
  return deposit, read
end
local deposit, read = account(10)
deposit(5)
print(read())

-- Variable arguments.
local function info(...)
  local count = select("#", ...)
  local last = select(-1, ...)
  return count, last, table.pack(...).n
end
print(info(1, nil, 3))
print(info(nil, nil))
print((select(2, "a", "b", "c")))
print(select(2, "a", "b", "c"))

local function sum(...)
  local total = 0
  for _, v in ipairs({ ... }) do total = total + v end
  return total
end
print(sum(1, 2, 3, 4), sum())

-- Multiple returns are adjusted by where the call sits.
local function two() return 1, 2 end
local x, y, z = two()
print(x, y, z)
print(two(), two())
print((two()))
local packed = { two(), two() }
print(#packed)

-- Tail calls do not grow the stack.
local function loop(n, acc)
  if n == 0 then return acc end
  return loop(n - 1, acc + n)
end
print(loop(100000, 0))

-- Recursion and the colon syntax.
local function fact(n) return n <= 1 and 1 or n * fact(n - 1) end
print(fact(10), fact(20))
local obj = { v = 7 }
function obj:get(extra) return self.v + (extra or 0) end
print(obj:get(), obj.get(obj, 1), obj.get({ v = 1 }))

-- Functions are values.
local ops = { add = function(a, b) return a + b end, mul = function(a, b) return a * b end }
for _, name in ipairs({ "add", "mul" }) do print(name, ops[name](6, 7)) end
print((function(...) return select("#", ...) end)(nil, nil, nil))
