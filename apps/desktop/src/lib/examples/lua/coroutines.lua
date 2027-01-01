-- A coroutine runs until it yields; resume sends values in, yield sends values out.
local co = coroutine.create(function(a, b)
  print("start", a, b)
  local c = coroutine.yield(a + b)
  print("got", c)
  local d, e = coroutine.yield(c * 2)
  print("got", d, e)
  return "finished", 99
end)
print(coroutine.status(co))
print(coroutine.resume(co, 1, 2))
print(coroutine.status(co))
print(coroutine.resume(co, 10))
print(coroutine.resume(co, "x", "y"))
print(coroutine.status(co), coroutine.resume(co))

-- wrap makes a plain function; a generator is the classic use.
local function range(n)
  return coroutine.wrap(function()
    for i = 1, n do coroutine.yield(i) end
  end)
end
local joined = ""
for v in range(4) do joined = joined .. v .. " " end
print(joined)

-- Producer and consumer exchanging values.
local producer = coroutine.create(function()
  for _, item in ipairs({ "a", "b", "c" }) do coroutine.yield(item) end
  return nil
end)
while true do
  local ok, item = coroutine.resume(producer)
  if not item then break end
  print("consumed", item)
end

-- Where am I?
print(coroutine.isyieldable())
local main, is_main = coroutine.running()
print(type(main), is_main)
coroutine.wrap(function()
  print(coroutine.isyieldable(), select(2, coroutine.running()))
end)()

-- Errors stay inside the coroutine and come back as a result.
local bad = coroutine.create(function() error("boom") end)
print(coroutine.resume(bad))
print(coroutine.status(bad))
local bad_error = coroutine.create(function() error({ code = 7 }) end)
local _, err = coroutine.resume(bad_error)
print(type(err), err.code)

-- close ends a suspended coroutine early.
local sleeper = coroutine.create(function() coroutine.yield() end)
coroutine.resume(sleeper)
print(coroutine.status(sleeper), coroutine.close(sleeper), coroutine.status(sleeper))
print(pcall(coroutine.wrap(function() error("inside wrap") end)))
