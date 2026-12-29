//! Every shipped challenge can be solved in both languages, and cannot be passed by an
//! empty or lazy answer. The reference solutions exist only here: the app never ships them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::AtomicBool;

use atlas_core::format::{self, Compare, Item, Starter, TestCase};
use atlas_core::seed;
use atlas_runner::Language::{self, Javascript, Lua};
use atlas_runner::judge::{Case, Limits, Report, TOTAL_TIMEOUT, Task, judge};

struct Challenge {
    key: String,
    starter: Starter,
    any_order: bool,
    tests: Vec<TestCase>,
}

/// The shipped challenges by function name.
fn shipped() -> BTreeMap<String, Challenge> {
    let mut all = BTreeMap::new();
    for json in seed::SEEDS {
        for item in format::parse(json).unwrap().items {
            if let Item::Challenge {
                key,
                function,
                starter,
                compare,
                tests,
                ..
            } = item
            {
                let challenge = Challenge {
                    key: key.expect("every shipped challenge has a key"),
                    starter,
                    any_order: compare == Compare::AnyOrder,
                    tests,
                };
                assert!(all.insert(function, challenge).is_none(), "one name each");
            }
        }
    }
    all
}

fn run(language: Language, source: &str, function: &str, challenge: &Challenge) -> Report {
    let task = Task {
        language,
        source: source.into(),
        function: function.into(),
        cases: challenge
            .tests
            .iter()
            .map(|t| Case {
                args: t.args.clone(),
                expected: t.expected.clone(),
                hidden: t.hidden,
            })
            .collect(),
        any_order: challenge.any_order,
    };
    let program = Path::new(env!("CARGO_BIN_EXE_atlas-runner"));
    // What is checked is the answers: a loaded machine must not fail a right one on time.
    let limits = Limits {
        test: TOTAL_TIMEOUT,
        total: TOTAL_TIMEOUT,
    };
    judge(program, &task, limits, &AtomicBool::new(false))
}

fn failures(report: &Report) -> String {
    let failed = report.tests.iter().enumerate();
    let failed = failed.filter(|(_, t)| t.status != atlas_runner::judge::Status::Passed);
    format!(
        "{:?} {:?}",
        report.error,
        failed
            .map(|(i, t)| (i, t.status, &t.error))
            .collect::<Vec<_>>()
    )
}

#[test]
fn about_thirty_challenges_with_examples_and_hidden_tests() {
    let all = shipped();
    assert_eq!(all.len(), 31);
    let keys: BTreeSet<&str> = all.values().map(|c| c.key.as_str()).collect();
    assert_eq!(keys.len(), 31);
    for (name, challenge) in &all {
        assert!(challenge.key.starts_with("atlas-"), "{name}");
        assert!(challenge.starter.lua.is_some() && challenge.starter.javascript.is_some());
        let hidden = challenge.tests.iter().filter(|t| t.hidden).count();
        assert!(challenge.tests.len() - hidden >= 2 && hidden >= 3, "{name}");
    }
    let named: BTreeSet<&str> = SOLUTIONS.iter().map(|s| s.0).collect();
    assert_eq!(named, all.keys().map(String::as_str).collect());
    assert_eq!(SOLUTIONS.len(), all.len());
}

#[test]
fn the_reference_solutions_pass_every_test_in_both_languages() {
    let all = shipped();
    for (function, lua, javascript) in SOLUTIONS {
        for (language, source) in [(Lua, lua), (Javascript, javascript)] {
            let report = run(language, source, function, &all[*function]);
            assert!(
                report.all_passed(),
                "{function} in {language:?}: {}",
                failures(&report)
            );
        }
    }
}

#[test]
fn empty_and_lazy_answers_fail() {
    for (function, challenge) in shipped() {
        let starter = &challenge.starter;
        let first = challenge.tests[0].expected.to_string();
        for (language, source) in [
            (Lua, starter.lua.clone().unwrap()),
            (Javascript, starter.javascript.clone().unwrap()),
            (Lua, format!("function {function}(a) return a end")),
            (Javascript, format!("function {function}(a) {{ return a }}")),
            // Always the first example's answer.
            (
                Javascript,
                format!("function {function}() {{ return {first} }}"),
            ),
        ] {
            let report = run(language, &source, &function, &challenge);
            assert!(report.error.is_none(), "{source}: {:?}", report.error);
            assert!(!report.all_passed(), "{function}: {source}");
        }
    }
}

/// (function, Lua, JavaScript)
const SOLUTIONS: &[(&str, &str, &str)] = &[
    (
        "sum_list",
        "function sum_list(numbers) local s = 0 for _, n in ipairs(numbers) do s = s + n end return s end",
        "function sum_list(numbers) { return numbers.reduce((s, n) => s + n, 0) }",
    ),
    (
        "largest_number",
        "function largest_number(numbers) local best for _, n in ipairs(numbers) do if not best or n > best then best = n end end return best end",
        "function largest_number(numbers) { return numbers.length ? Math.max(...numbers) : null }",
    ),
    (
        "reverse_list",
        "function reverse_list(items) local out = {} for i = #items, 1, -1 do out[#out + 1] = items[i] end return out end",
        "function reverse_list(items) { return [...items].reverse() }",
    ),
    (
        "remove_duplicates",
        "function remove_duplicates(numbers) local seen, out = {}, {} for _, n in ipairs(numbers) do if not seen[n] then seen[n] = true out[#out + 1] = n end end return out end",
        "function remove_duplicates(numbers) { return [...new Set(numbers)] }",
    ),
    (
        "reverse_text",
        "function reverse_text(text) return text:reverse() end",
        "function reverse_text(text) { return [...text].reverse().join('') }",
    ),
    (
        "count_vowels",
        "function count_vowels(text) local _, n = text:gsub('[aeiouAEIOU]', '') return n end",
        "function count_vowels(text) { return (text.match(/[aeiou]/gi) || []).length }",
    ),
    (
        "is_palindrome",
        "function is_palindrome(text) local t = text:lower():gsub('[^%a%d]', '') return t == t:reverse() end",
        "function is_palindrome(text) { const t = text.toLowerCase().replace(/[^a-z0-9]/g, ''); return t === [...t].reverse().join('') }",
    ),
    (
        "shift_letters",
        "function shift_letters(text, shift) return (text:gsub('%l', function(c) return string.char((c:byte() - 97 + shift) % 26 + 97) end)) end",
        "function shift_letters(text, shift) { return text.replace(/[a-z]/g, c => String.fromCharCode((c.charCodeAt(0) - 97 + shift) % 26 + 97)) }",
    ),
    (
        "encode_runs",
        "function encode_runs(text) local out, i = {}, 1 while i <= #text do local c, j = text:sub(i, i), i while text:sub(j + 1, j + 1) == c do j = j + 1 end out[#out + 1] = c .. (j - i + 1) i = j + 1 end return table.concat(out) end",
        "function encode_runs(text) { return (text.match(/(.)\\1*/g) || []).map(r => r[0] + r.length).join('') }",
    ),
    (
        "fizz_buzz",
        "function fizz_buzz(n) local out = {} for i = 1, n do if i % 15 == 0 then out[i] = 'FizzBuzz' elseif i % 3 == 0 then out[i] = 'Fizz' elseif i % 5 == 0 then out[i] = 'Buzz' else out[i] = tostring(i) end end return out end",
        "function fizz_buzz(n) { return Array.from({ length: n }, (_, k) => { const i = k + 1; return i % 15 === 0 ? 'FizzBuzz' : i % 3 === 0 ? 'Fizz' : i % 5 === 0 ? 'Buzz' : String(i) }) }",
    ),
    (
        "greatest_common_divisor",
        "function greatest_common_divisor(a, b) while b ~= 0 do a, b = b, a % b end return a end",
        "function greatest_common_divisor(a, b) { return b === 0 ? a : greatest_common_divisor(b, a % b) }",
    ),
    (
        "is_prime",
        "function is_prime(n) if n < 2 then return false end local d = 2 while d * d <= n do if n % d == 0 then return false end d = d + 1 end return true end",
        "function is_prime(n) { if (n < 2) return false; for (let d = 2; d * d <= n; d++) if (n % d === 0) return false; return true }",
    ),
    (
        "average",
        "function average(numbers) local s = 0 for _, n in ipairs(numbers) do s = s + n end return s / #numbers end",
        "function average(numbers) { return numbers.reduce((s, n) => s + n, 0) / numbers.length }",
    ),
    (
        "pair_with_sum",
        "function pair_with_sum(numbers, target) local seen = {} for i, n in ipairs(numbers) do local j = seen[target - n] if j then return {j - 1, i - 1} end seen[n] = i end return {} end",
        "function pair_with_sum(numbers, target) { const seen = new Map(); for (let i = 0; i < numbers.length; i++) { if (seen.has(target - numbers[i])) return [seen.get(target - numbers[i]), i]; seen.set(numbers[i], i) } return [] }",
    ),
    (
        "count_words",
        "function count_words(text) local out = {} for w in text:gmatch('%a+') do out[w] = (out[w] or 0) + 1 end return out end",
        "function count_words(text) { const out = {}; for (const w of text.split(' ')) if (w) out[w] = (out[w] || 0) + 1; return out }",
    ),
    (
        "are_anagrams",
        "function are_anagrams(first, second) local function key(w) local t = {} for c in w:gmatch('.') do t[#t + 1] = c end table.sort(t) return table.concat(t) end return key(first) == key(second) end",
        "function are_anagrams(first, second) { const key = w => [...w].sort().join(''); return key(first) === key(second) }",
    ),
    (
        "common_values",
        "function common_values(first, second) local have, out = {}, {} for _, n in ipairs(first) do have[n] = true end for _, n in ipairs(second) do if have[n] then out[#out + 1] = n have[n] = nil end end return out end",
        "function common_values(first, second) { const other = new Set(second); return [...new Set(first)].filter(n => other.has(n)) }",
    ),
    (
        "balanced_brackets",
        "function balanced_brackets(text) local close, stack = {[')'] = '(', [']'] = '[', ['}'] = '{'}, {} for c in text:gmatch('.') do if close[c] then if table.remove(stack) ~= close[c] then return false end else stack[#stack + 1] = c end end return #stack == 0 end",
        "function balanced_brackets(text) { const close = { ')': '(', ']': '[', '}': '{' }, stack = []; for (const c of text) { if (c in close) { if (stack.pop() !== close[c]) return false } else stack.push(c) } return stack.length === 0 }",
    ),
    (
        "evaluate_postfix",
        "function evaluate_postfix(tokens) local s = {} for _, t in ipairs(tokens) do local n = tonumber(t) if n then s[#s + 1] = n else local b, a = table.remove(s), table.remove(s) if t == '+' then s[#s + 1] = a + b elseif t == '-' then s[#s + 1] = a - b else s[#s + 1] = a * b end end end return s[1] end",
        "function evaluate_postfix(tokens) { const s = []; for (const t of tokens) { if (t === '+' || t === '-' || t === '*') { const b = s.pop(), a = s.pop(); s.push(t === '+' ? a + b : t === '-' ? a - b : a * b) } else s.push(Number(t)) } return s[0] }",
    ),
    (
        "remove_pairs",
        "function remove_pairs(text) local s = {} for c in text:gmatch('.') do if s[#s] == c then s[#s] = nil else s[#s + 1] = c end end return table.concat(s) end",
        "function remove_pairs(text) { const s = []; for (const c of text) { if (s[s.length - 1] === c) s.pop(); else s.push(c) } return s.join('') }",
    ),
    (
        "binary_search",
        "function binary_search(numbers, target) local lo, hi = 1, #numbers while lo <= hi do local mid = (lo + hi) // 2 if numbers[mid] == target then return mid - 1 elseif numbers[mid] < target then lo = mid + 1 else hi = mid - 1 end end return -1 end",
        "function binary_search(numbers, target) { let lo = 0, hi = numbers.length - 1; while (lo <= hi) { const mid = (lo + hi) >> 1; if (numbers[mid] === target) return mid; if (numbers[mid] < target) lo = mid + 1; else hi = mid - 1 } return -1 }",
    ),
    (
        "insert_position",
        "function insert_position(numbers, value) for i, n in ipairs(numbers) do if n >= value then return i - 1 end end return #numbers end",
        "function insert_position(numbers, value) { const i = numbers.findIndex(n => n >= value); return i < 0 ? numbers.length : i }",
    ),
    (
        "count_in_sorted",
        "function count_in_sorted(numbers, target) local c = 0 for _, n in ipairs(numbers) do if n == target then c = c + 1 end end return c end",
        "function count_in_sorted(numbers, target) { return numbers.filter(n => n === target).length }",
    ),
    (
        "sort_numbers",
        "function sort_numbers(numbers) table.sort(numbers) return numbers end",
        "function sort_numbers(numbers) { return [...numbers].sort((a, b) => a - b) }",
    ),
    (
        "merge_sorted",
        "function merge_sorted(first, second) local out, i, j = {}, 1, 1 while i <= #first or j <= #second do if j > #second or (i <= #first and first[i] <= second[j]) then out[#out + 1] = first[i] i = i + 1 else out[#out + 1] = second[j] j = j + 1 end end return out end",
        "function merge_sorted(first, second) { return [...first, ...second].sort((a, b) => a - b) }",
    ),
    (
        "sort_words",
        "function sort_words(words) table.sort(words, function(a, b) if #a ~= #b then return #a < #b end return a < b end) return words end",
        "function sort_words(words) { return [...words].sort((a, b) => a.length - b.length || (a < b ? -1 : a > b ? 1 : 0)) }",
    ),
    (
        "fibonacci",
        "function fibonacci(n) local a, b = 0, 1 for _ = 1, n do a, b = b, a + b end return a end",
        "function fibonacci(n) { let a = 0, b = 1; for (let i = 0; i < n; i++) [a, b] = [b, a + b]; return a }",
    ),
    (
        "climb_stairs",
        "function climb_stairs(steps) local a, b = 1, 1 for _ = 2, steps do a, b = b, a + b end return b end",
        "function climb_stairs(steps) { let a = 1, b = 1; for (let i = 2; i <= steps; i++) [a, b] = [b, a + b]; return b }",
    ),
    (
        "flatten",
        "function flatten(nested, out) out = out or {} for _, v in ipairs(nested) do if type(v) == 'table' then flatten(v, out) else out[#out + 1] = v end end return out end",
        "function flatten(nested) { return nested.flatMap(v => Array.isArray(v) ? flatten(v) : [v]) }",
    ),
    (
        "best_run_sum",
        "function best_run_sum(numbers) local best, run = numbers[1], numbers[1] for i = 2, #numbers do run = math.max(numbers[i], run + numbers[i]) best = math.max(best, run) end return best end",
        "function best_run_sum(numbers) { let best = numbers[0], run = numbers[0]; for (const n of numbers.slice(1)) { run = Math.max(n, run + n); best = Math.max(best, run) } return best }",
    ),
    (
        "fewest_coins",
        "function fewest_coins(coins, amount) local best = {[0] = 0} for a = 1, amount do for _, c in ipairs(coins) do local rest = best[a - c] if rest and (not best[a] or rest + 1 < best[a]) then best[a] = rest + 1 end end end return best[amount] or -1 end",
        "function fewest_coins(coins, amount) { const best = [0]; for (let a = 1; a <= amount; a++) { best[a] = Infinity; for (const c of coins) if (c <= a) best[a] = Math.min(best[a], best[a - c] + 1) } return best[amount] === Infinity ? -1 : best[amount] }",
    ),
];
