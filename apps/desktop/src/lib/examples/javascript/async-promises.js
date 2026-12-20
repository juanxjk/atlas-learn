// There are no timers here. Everything below is ordered by microtasks, and the
// runner waits for them to finish after the script ends.
const log = [];
const say = (text) => { log.push(text); };

say("sync 1");
Promise.resolve().then(() => say("then 1")).then(() => say("then 2"));
queueMicrotask(() => say("microtask"));
(async () => {
  say("async start");
  await null;
  say("async after await");
})();
say("sync 2");

// Combinators.
const ok = (v) => Promise.resolve(v);
const fail = (m) => Promise.reject(new Error(m));

async function main() {
  console.log("all:", JSON.stringify(await Promise.all([ok(1), 2, ok(3)])));
  const settled = await Promise.allSettled([ok("a"), fail("b")]);
  console.log("settled:", settled.map((r) => r.status + ":" + (r.value ?? r.reason.message)).join(" "));
  console.log("race:", await Promise.race([ok("first"), ok("second")]));
  console.log("any:", await Promise.any([fail("x"), ok("winner")]));
  try { await Promise.any([fail("x"), fail("y")]); } catch (e) { console.log(e.name, e.errors.length); }
  try { await Promise.all([ok(1), fail("nope")]); } catch (e) { console.log("all rejected:", e.message); }

  const result = await fail("late").catch((e) => "recovered from " + e.message).finally(() => console.log("finally runs"));
  console.log(result);

  const { promise, resolve } = Promise.withResolvers();
  resolveSoon(resolve);
  console.log("resolver:", await promise);

  // Async generators and for await.
  async function* ticks() { for (let i = 1; i <= 3; i++) { await null; yield i; } }
  let sum = 0;
  for await (const t of ticks()) sum += t;
  console.log("for await sum:", sum);
  for await (const v of [ok("x"), "y"]) console.log("item", v);

  // Sequential and parallel awaits give the same values.
  const steps = [];
  for (const n of [1, 2, 3]) steps.push(await ok(n * 2));
  console.log("sequential:", steps.join());
  console.log("ordered log:", log.join(" | "));
}
function resolveSoon(resolve) { queueMicrotask(() => resolve("resolved by a microtask")); }

main().then(() => console.log("main done"));
console.log("main started");
