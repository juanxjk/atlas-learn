-- A class is a table used as the __index of its instances.
local Animal = {}
Animal.__index = Animal

function Animal.new(name, sound)
  local self = setmetatable({}, Animal)
  self.name, self.sound = name, sound or "..."
  return self
end
function Animal:speak() return self.name .. " says " .. self.sound end
function Animal:kind() return "animal" end
Animal.__tostring = function(a) return a:kind() .. ":" .. a.name end

-- Dog inherits from Animal and overrides a method.
local Dog = setmetatable({}, { __index = Animal })
Dog.__index = Dog
Dog.__tostring = Animal.__tostring

function Dog.new(name)
  local self = Animal.new(name, "woof")
  return setmetatable(self, Dog)
end
function Dog:kind() return "dog" end
function Dog:speak()
  return Animal.speak(self) .. " (and wags)"
end

local generic, rex = Animal.new("Thing"), Dog.new("Rex")
print(generic:speak())
print(rex:speak())
print(tostring(generic), tostring(rex))
print(getmetatable(rex) == Dog, rawget(rex, "speak"), rex.kind == Dog.kind)

-- A mixin copies functions into a class.
local Serializable = {
  serialize = function(self)
    local keys = {}
    for k in pairs(self) do keys[#keys + 1] = k end
    table.sort(keys)
    for i, k in ipairs(keys) do keys[i] = k .. "=" .. tostring(self[k]) end
    return "{" .. table.concat(keys, ";") .. "}"
  end,
}
for name, fn in pairs(Serializable) do Dog[name] = fn end
print(rex:serialize())

-- Privacy through a closure: balance cannot be reached from outside.
local function Wallet(initial)
  local balance = initial
  local self = {}
  function self.add(n) balance = balance + n; return self end
  function self.total() return balance end
  return self
end
local w = Wallet(10)
w.add(5).add(5)
print(w.total(), w.balance)
