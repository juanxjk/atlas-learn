local function show(t)
  local parts = {}
  for i, v in ipairs(t) do parts[i] = tostring(v) end
  return "{" .. table.concat(parts, ", ") .. "}"
end

local list = { 10, 20, 30 }
list[#list + 1] = 40
table.insert(list, 50)
table.insert(list, 1, 5)
print(show(list), #list)
print(table.remove(list), table.remove(list, 1), show(list))

-- Records and nested tables.
local person = { name = "Ana", langs = { "lua", "js" }, ["full name"] = "Ana B." }
print(person.name, person["full name"], person.langs[2], #person.langs)
person.age = 30
person.name = nil
print(person.name, person.age)

-- ipairs stops at the first nil; pairs visits everything (order is not promised).
local mixed = { 1, 2, nil, 4, x = "y" }
local n = 0
for _ in ipairs(mixed) do n = n + 1 end
local total = 0
for _ in pairs(mixed) do total = total + 1 end
print("ipairs:", n, "pairs:", total)

-- Sorting needs a consistent comparator.
local words = { "pear", "fig", "banana", "kiwi" }
table.sort(words)
print(table.concat(words, " "))
table.sort(words, function(a, b)
  if #a ~= #b then return #a < #b end
  return a < b
end)
print(table.concat(words, " "))

-- pack, unpack, move.
local packed = table.pack("a", nil, "c")
print(packed.n, table.unpack(packed, 1, packed.n))
print(table.unpack({ 1, 2, 3 }, 2))
print(show(table.move({ 1, 2, 3 }, 1, 3, 3, { 9, 9 })))

-- next and the raw functions.
print(next({}), next({ 7 }))
local guarded = setmetatable({}, { __newindex = function() error("blocked") end })
rawset(guarded, "k", "v")
print(rawget(guarded, "k"), rawlen({ 1, 2, 3 }), rawequal(guarded, guarded))

-- Table values are references.
local a = { 1 }
local b = a
b[1] = 99
print(a[1], a == b, a == { 99 })

-- A sparse key does not extend the length reliably, so avoid depending on it.
local sparse = {}
sparse[1000] = true
print(#sparse == 0 or #sparse == 1000, sparse[1000])
