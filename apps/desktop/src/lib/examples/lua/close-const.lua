local function resource(name)
  return setmetatable({ name = name }, {
    __close = function(self, err)
      print("close " .. self.name .. (err and (" after error: " .. tostring(err)) or ""))
    end,
  })
end

-- Variables marked <close> are closed in reverse order when the scope ends.
do
  local a <close> = resource("a")
  local b <close> = resource("b")
  print("inside the block")
end

-- They also close when a function returns, with the result already computed.
local function work()
  local r <close> = resource("work")
  return "result"
end
print(work())

-- ...and when the scope is left by an error. The handler sees the error value.
print(pcall(function()
  local r <close> = resource("risky")
  error("oops", 0)
end))

-- ...and on break and goto.
for i = 1, 3 do
  local r <close> = resource("loop" .. i)
  if i == 2 then break end
end

-- nil and false are allowed and ignored.
do
  local nothing <close> = nil
  local no <close> = false
  print("nil and false are fine")
end

-- Values without __close are refused when declared.
print(pcall(function() local bad <close> = {} end))

-- <const> values cannot change.
local ratio <const> = 3
local name <const> = "const"
print(ratio * 2, name)

-- Inside a coroutine, closing runs when the coroutine is closed.
local co = coroutine.create(function()
  local r <close> = resource("in-coroutine")
  coroutine.yield("paused")
end)
print(coroutine.resume(co))
print(coroutine.close(co))
