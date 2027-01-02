// try, catch and finally run in a fixed order.
function flow(fail) {
  const steps = [];
  try {
    steps.push("try");
    if (fail) throw new Error("boom");
    steps.push("end of try");
  } catch (e) {
    steps.push("catch " + e.message);
  } finally {
    steps.push("finally");
  }
  return steps.join(" > ");
}
console.log(flow(false));
console.log(flow(true));

// finally runs even after return, and its own return wins.
const early = () => { try { return "from try"; } finally { console.log("finally before return"); } };
const override = () => { try { return "from try"; } finally { return "from finally"; } };
console.log(early(), override());
try { try { throw new Error("inner"); } finally { console.log("inner cleanup"); } } catch (e) { console.log("outer got", e.message); }
try { null.x; } catch { console.log("optional catch binding"); }

// Error objects.
const err = new Error("something broke", { cause: new RangeError("the cause") });
console.log(err.name, err.message, err.cause.name, err instanceof Error, String(err));
console.log(typeof err.stack, Object.prototype.toString.call(err), JSON.stringify(err), Error.prototype.name);

// Custom errors extend Error.
class HttpError extends Error {
  constructor(status, message, options) {
    super(message, options);
    this.name = "HttpError";
    this.status = status;
  }
}
try { throw new HttpError(404, "not found"); }
catch (e) { console.log(e.name, e.status, e.message, e instanceof HttpError, e instanceof Error, `${e}`); }

// The built-in types and what raises them.
const attempts = [
  () => null.x, () => undefined(), () => notDefined, () => new Array(-1), () => "x".repeat(-1),
  () => decodeURIComponent("%"), () => JSON.parse("{"), () => BigInt("x"), () => (1).toFixed(101),
  () => { "use strict"; Object.freeze([1]).push(2); }, () => new (class A { constructor() { this.x; } })().y.z,
  () => Symbol() + "", () => eval("1 +"), () => { class B extends Object { constructor() { this.a = 1; } } new B(); },
];
console.log(attempts.map((f) => { try { f(); return "none"; } catch (e) { return e.name; } }).join(" "));

// Explicit resource management: using and DisposableStack release things in reverse order,
// even when an error leaves the block.
const releasable = (name) => ({ [Symbol.dispose]() { console.log("released " + name); } });
try {
  using first = releasable("first");
  using second = releasable("second");
  throw new Error("leaving early");
} catch (e) { console.log("after release:", e.message); }
{
  const stack = new DisposableStack();
  stack.use(releasable("stacked"));
  stack.defer(() => console.log("deferred callback"));
  stack.dispose();
}

// AggregateError holds several errors.
const many = new AggregateError([new Error("a"), new TypeError("b")], "several");
console.log(many.name, many.message, many.errors.map((e) => e.name).join());

// Rethrowing, and throwing things that are not errors.
try {
  try { throw new TypeError("first"); }
  catch (e) { if (!(e instanceof RangeError)) throw new Error("wrapped", { cause: e }); }
} catch (e) { console.log(e.message, "<-", e.cause.message); }
for (const value of [42, "text", { code: 7 }, null]) {
  try { throw value; } catch (e) { console.log(typeof e, JSON.stringify(e)); }
}
const results = ["1", "x", "3"].map((s) => { const n = Number(s); if (Number.isNaN(n)) return "bad:" + s; return n; });
console.log(results.join());
// An uncaught throw ends the script. The runner then reports it as an error, and
// non-Error values are shown as `thrown: ...`. It is left out so this example finishes.
