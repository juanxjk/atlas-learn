// The iterator protocol: an object with next() returning { value, done }.
const countdown = {
  from: 3,
  [Symbol.iterator]() {
    let n = this.from;
    return { next: () => (n > 0 ? { value: n--, done: false } : { value: undefined, done: true }) };
  },
};
console.log([...countdown].join(" "), Array.from(countdown).length);

// Generators build iterators with yield.
function* letters() {
  yield "a";
  yield* ["b", "c"];
  return "done";
}
console.log([...letters()].join(""));
const g = letters();
console.log(JSON.stringify([g.next(), g.next(), g.next(), g.next(), g.next()]));

// Values flow into a generator through next(value).
function* conversation() {
  const name = yield "name?";
  const age = yield `hi ${name}, age?`;
  return `${name} is ${age}`;
}
const talk = conversation();
console.log(talk.next().value, talk.next("Ana").value, talk.next(30).value);

// return and throw end or redirect a generator, and finally blocks run.
function* guarded() {
  try { yield 1; yield 2; }
  catch (e) { yield "caught " + e; }
  finally { console.log("cleanup"); }
}
const r = guarded(); r.next();
console.log(JSON.stringify(r.return("early")), JSON.stringify(r.next()));
const t = guarded(); t.next();
console.log(t.throw("boom").value, t.next().done);
for (const v of guarded()) { if (v === 1) break; }

// Infinite sequences are fine when consumed lazily.
function* naturals() { let n = 1; while (true) yield n++; }
function* take(it, n) { let i = 0; for (const v of it) { if (i++ >= n) return; yield v; } }
function* mapping(it, f) { for (const v of it) yield f(v); }
console.log([...take(mapping(naturals(), (x) => x * x), 5)].join(","));

// Iterator helpers work on any iterator.
const helped = naturals().filter((x) => x % 2 === 0).map((x) => x * 10).take(3).toArray();
console.log(JSON.stringify(helped));
console.log(Iterator.from([5, 6, 7]).drop(1).toArray().join(), [1, 2, 3].values().reduce((a, b) => a + b));
console.log([4, 5].values().some((x) => x > 4), [4, 5].values().every((x) => x > 4), [4, 5].values().find((x) => x > 4));
console.log([[1, 2], [3]].values().flatMap((x) => x).toArray().join(), typeof naturals().next);
const entries = Object.entries({ a: 1, b: 2 });
for (const [i, [k, v]] of entries.entries()) console.log(i, k, v);
console.log(Object.prototype.toString.call(naturals()), [..."ab"].keys().toArray().join());
