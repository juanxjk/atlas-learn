// Three ways to write a function.
function add(a, b) { return a + b; }
const mul = function (a, b) { return a * b; };
const sub = (a, b) => a - b;
console.log(add(2, 3), mul(2, 3), sub(2, 3), add.name, sub.length);

// Default and rest parameters.
function greet(name = "friend", ...extras) {
  return `hi ${name} +${extras.length}`;
}
console.log(greet(), greet("Ana"), greet(undefined, 1, 2, 3));

// Closures keep their variables alive.
function counter(start = 0) {
  let n = start;
  return { next: () => ++n, reset: () => (n = start) };
}
const c = counter(10);
console.log(c.next(), c.next(), c.reset(), c.next());

function memoize(fn) {
  const cache = new Map();
  let hits = 0;
  const wrapped = (n) => {
    if (cache.has(n)) { hits++; return cache.get(n); }
    const value = fn(n);
    cache.set(n, value);
    return value;
  };
  wrapped.hits = () => hits;
  return wrapped;
}
const slowSquare = (n) => n * n;
const fast = memoize(slowSquare);
console.log(fast(9), fast(9), fast(9), fast.hits());

// Currying and composition.
const curry = (f) => (a) => (b) => f(a, b);
const compose = (...fns) => (x) => fns.reduceRight((acc, f) => f(acc), x);
console.log(curry(add)(1)(2), compose((x) => x + 1, (x) => x * 2)(5));

// this: methods get it from the call, arrows keep the outer one.
const user = {
  name: "Ana",
  hello() { return "hello " + this.name; },
  later() { return [1].map(() => this.name)[0]; },
  arrow: () => typeof this,
};
console.log(user.hello(), user.later(), user.arrow());
const detached = user.hello;
console.log(detached.call({ name: "Bob" }), detached.apply({ name: "Cy" }, []));
const bound = detached.bind({ name: "Di" });
console.log(bound(), bound.call({ name: "ignored" }));

// Recursion, IIFE and the arguments object.
const fib = (n) => (n < 2 ? n : fib(n - 1) + fib(n - 2));
console.log(fib(20), (function () { return arguments.length; })(1, 2, 3));
console.log((() => "run once")(), (function fact(n) { return n <= 1 ? 1 : n * fact(n - 1); })(6));
console.log(typeof function* () {}, (async () => {}).constructor.name);
