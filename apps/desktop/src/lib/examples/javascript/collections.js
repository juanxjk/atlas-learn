// Collections do not print usefully, so convert them to arrays or JSON first.
const show = (x) => JSON.stringify([...x]);

const map = new Map([["a", 1], ["b", 2]]);
map.set("c", 3).set("a", 10);
console.log(show(map), map.size, map.get("a"), map.has("z"), map.get("z"));
map.delete("b");
console.log(show(map.keys()), show(map.values()), JSON.stringify(Object.fromEntries(map)));
for (const [k, v] of map) console.log(k, "=>", v);
map.forEach((v, k) => console.log("forEach", k, v));

// Keys can be anything, and NaN equals NaN as a key.
const objKey = { id: 1 };
const odd = new Map([[objKey, "object"], [NaN, "not a number"], [0, "zero"]]);
console.log(odd.get(objKey), odd.get({ id: 1 }), odd.get(NaN), odd.get(-0));

const set = new Set([3, 1, 3, 2, 1]);
set.add(4).add(1);
console.log(show(set), set.size, set.has(2), set.delete(9));
console.log(show(new Set("hello")), show([...new Set([1, 2, 2, 3])].map((x) => x * 2)));

// Set operations are built in.
const x = new Set([1, 2, 3]);
const y = new Set([2, 3, 4]);
console.log(show(x.union(y)), show(x.intersection(y)), show(x.difference(y)), show(x.symmetricDifference(y)));
console.log(x.isSubsetOf(new Set([1, 2, 3, 4])), x.isSupersetOf(new Set([1])), x.isDisjointFrom(new Set([9])));

// Grouping.
const words = ["apple", "avocado", "banana", "blueberry", "cherry"];
console.log(JSON.stringify(Object.groupBy(words, (w) => w[0])));
console.log(show(Map.groupBy(words, (w) => w.length).keys()));

// Insertion order is kept, and a Map is not an object.
const ordered = new Map();
["z", "y", "x"].forEach((k, i) => ordered.set(k, i));
console.log(show(ordered.keys()), typeof ordered, Object.keys(ordered).length);

// Weak collections hold objects without keeping them alive. They cannot be listed.
const privateData = new WeakMap();
class Account {
  constructor(owner, pin) { this.owner = owner; privateData.set(this, { pin }); }
  check(pin) { return privateData.get(this).pin === pin; }
}
const acct = new Account("Ana", 1234);
console.log(acct.check(1234), acct.check(1), JSON.stringify(acct), privateData.has(acct));

const seen = new WeakSet();
const visit = (o) => (seen.has(o) ? "again" : (seen.add(o), "first"));
console.log(visit(acct), visit(acct), visit({}));
try { new WeakSet().add("text"); } catch (e) { console.log(e.name); }

// A WeakRef is only created here; reading it after a collection is never reliable.
const ref = new WeakRef(acct);
console.log(ref.deref() === acct, typeof FinalizationRegistry);
