const s1 = Symbol("id");
const s2 = Symbol("id");
console.log(s1 === s2, s1.description, s1.toString(), Symbol.for("app") === Symbol.for("app"));
console.log(Symbol.keyFor(Symbol.for("app")), Symbol.keyFor(s1), typeof s1);

const tagged = { [s1]: 1, visible: true };
console.log(JSON.stringify(tagged), Object.keys(tagged).length, Object.getOwnPropertySymbols(tagged).length);

// Well-known symbols change how the language treats an object.
const money = {
  amount: 5,
  [Symbol.toPrimitive](hint) { return hint === "number" ? this.amount : `$${this.amount}`; },
};
console.log(+money, `${money}`, money + 1);
class Even { static [Symbol.hasInstance](n) { return n % 2 === 0; } }
console.log(4 instanceof Even, 3 instanceof Even);
const range = { *[Symbol.iterator]() { yield* [1, 2, 3]; } };
console.log([...range].join(), Math.max(...range));
console.log(Object.prototype.toString.call({ [Symbol.toStringTag]: "Custom" }));

// A Proxy intercepts operations on another object.
const log = [];
const target = { name: "Ana", age: 30, role: "admin" };
const watched = new Proxy(target, {
  get(t, key, receiver) { log.push("get " + String(key)); return Reflect.get(t, key, receiver); },
  set(t, key, value) {
    if (key === "age" && typeof value !== "number") throw new TypeError("age must be a number");
    log.push("set " + key);
    return Reflect.set(t, key, value);
  },
  has(t, key) { return !key.startsWith("_") && key in t; },
  deleteProperty(t, key) { log.push("delete " + key); return delete t[key]; },
  ownKeys(t) { return Reflect.ownKeys(t).filter((k) => k !== "age"); },
});
watched.age = 31;
console.log(watched.name, watched.age, "name" in watched, "_x" in watched);
try { watched.age = "old"; } catch (e) { console.log(e.message); }
delete watched.role;
console.log(log.join(", "), Object.keys(watched).join(), target.age);

// Default values and function interception.
const withDefault = new Proxy({}, { get: (t, k) => (k in t ? t[k] : `no ${String(k)}`) });
withDefault.known = 1;
console.log(withDefault.known, withDefault.other);
const traced = new Proxy((a, b) => a + b, { apply(fn, thisArg, args) { return "sum=" + fn(...args); } });
console.log(traced(2, 3));
const { proxy, revoke } = Proxy.revocable({ v: 1 }, {});
console.log(proxy.v); revoke();
try { proxy.v; } catch (e) { console.log(e.name); }

// Reflect mirrors the basic operations as functions.
const obj = { a: 1 };
console.log(Reflect.has(obj, "a"), Reflect.ownKeys(obj).join(), Reflect.getPrototypeOf(obj) === Object.prototype);
console.log(Reflect.set(Object.freeze({ z: 1 }), "z", 2), Reflect.defineProperty(obj, "b", { value: 2 }), Reflect.apply(Math.max, null, [1, 5, 2]));
console.log(Reflect.construct(Date, [0]).toISOString(), Reflect.deleteProperty(obj, "a"), JSON.stringify(obj));
