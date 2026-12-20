const nums = [5, 3, 8, 1, 9, 2];
console.log(nums.map((n) => n * 2).join(), nums.filter((n) => n > 4).join());
console.log(nums.reduce((a, n) => a + n, 0), nums.find((n) => n > 5), nums.findIndex((n) => n > 5));
console.log(nums.findLast((n) => n < 5), nums.findLastIndex((n) => n < 5), nums.at(-1), nums.indexOf(8));
console.log(nums.some((n) => n > 8), nums.every((n) => n > 0), nums.includes(3), Array.isArray(nums));
console.log(nums.slice(1, 3).join(), nums.join("-"), [[1, [2]], [3]].flat(2).join(), [1, 2].flatMap((n) => [n, n * 10]).join());

// Copies that leave the original alone, and the older methods that do not.
console.log(nums.toSorted((a, b) => a - b).join(), nums.toReversed().join(), nums.with(0, 100).join());
console.log(nums.toSpliced(1, 2, "x").join(), nums.join());
const mutated = [...nums];
mutated.sort((a, b) => b - a);
mutated.splice(1, 1);
mutated.reverse();
mutated.push("end");
mutated.unshift("start");
console.log(mutated.join(), mutated.pop(), mutated.shift(), mutated.length);

// sort is stable, and without a comparator it sorts text.
const people = [["Ana", 30], ["Bo", 25], ["Cy", 30], ["Di", 25]];
console.log(people.toSorted((p, q) => p[1] - q[1]).map((p) => p[0]).join());
console.log([10, 9, 1].sort().join(), [10, 9, 1].sort((a, b) => a - b).join());

// Building arrays.
console.log(Array.from({ length: 4 }, (_, i) => i * i).join(), Array.of(7).length, new Array(3).fill(0).join());
console.log(Array.from("abc").join(), Array.from(new Set([1, 1, 2])).join(), [..."ab"].entries().toArray().join(";"));
console.log(JSON.stringify([1, , 3]), [1, , 3].length, 1 in [1, , 3], [3, 4].copyWithin(0, 1).join());

// Objects.
const o = { b: 2, a: 1, 10: "ten", 2: "two" };
console.log(Object.keys(o).join(), Object.values(o).join(), JSON.stringify(Object.entries({ x: 1 })));
console.log(JSON.stringify(Object.fromEntries([["k", 1], ["j", 2]])), JSON.stringify(Object.assign({}, { a: 1 }, { b: 2 })));
const frozen = Object.freeze({ v: 1 });
try { frozen.v = 2; } catch (e) { console.log("strict mode:", e.name); }
console.log(frozen.v, Object.isFrozen(frozen), Object.hasOwn(frozen, "v"), "toString" in frozen);

const hidden = {};
Object.defineProperty(hidden, "secret", { value: 42, enumerable: false });
Object.defineProperty(hidden, "computed", { get() { return this.secret + 1; }, enumerable: true });
console.log(JSON.stringify(hidden), hidden.secret, hidden.computed, Object.keys(hidden).join());
console.log(JSON.stringify(Object.getOwnPropertyDescriptors({ get g() { return 1; }, v: 2 }), (k, v) => typeof v === "function" ? "fn" : v));
const sealed = Object.seal({ s: 1 });
for (const change of [() => delete sealed.s, () => { sealed.t = 2; }]) {
  try { change(); } catch (e) { console.log("sealed:", e.name); }
}
console.log(JSON.stringify(sealed), Object.isSealed(sealed));

// Shallow copies share nested values.
const nested = { list: [1], n: 1 };
const shallow = { ...nested };
const deep = JSON.parse(JSON.stringify(nested));
nested.list.push(2); nested.n = 2;
console.log(JSON.stringify(shallow), JSON.stringify(deep));
