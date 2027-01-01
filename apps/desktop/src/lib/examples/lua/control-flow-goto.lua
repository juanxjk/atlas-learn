local n = 7
if n < 5 then
  print("small")
elseif n < 10 then
  print("medium")
else
  print("large")
end

-- while and repeat. In repeat, locals are still visible in the condition.
local i = 0
while i < 3 do i = i + 1 end
print("while ended at", i)
local tries = 0
repeat
  local done = tries >= 2
  tries = tries + 1
until done
print("repeat ran", tries, "times")

-- Numeric for: start, stop, step. The loop variable is a fresh local.
local joined = ""
for k = 1, 10, 4 do joined = joined .. k .. " " end
print(joined)
for k = 3, 1, -1 do print("down", k) end
for k = 0, 1, 0.25 do print("float", k) end
for k = 1, 0 do print("never") end

-- Generic for with a stateless iterator and a stateful one.
local function evens(limit, current)
  current = current + 2
  if current <= limit then return current end
end
for e in evens, 8, 0 do print("even", e) end

local function chars(s)
  local pos = 0
  return function()
    pos = pos + 1
    if pos <= #s then return pos, s:sub(pos, pos) end
  end
end
for pos, ch in chars("abc") do print(pos, ch) end

-- break and goto continue.
for k = 1, 10 do
  if k % 2 == 0 then goto continue end
  if k > 7 then break end
  print("odd", k)
  ::continue::
end

-- goto leaves several nested loops at once.
for a = 1, 3 do
  for b = 1, 3 do
    if a * b == 4 then
      print("found", a, b)
      goto found
    end
  end
end
::found::
print("after the loops")

do
  local retries = 0
  ::again::
  retries = retries + 1
  if retries < 3 then goto again end
  print("retries", retries)
end
