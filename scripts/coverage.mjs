#!/usr/bin/env node
// Measures test coverage of the frontend (Vitest, V8) and the Rust workspace (cargo-llvm-cov),
// prints a summary and writes coverage/report.md. It installs nothing and uploads nothing, and low
// coverage never fails it. It exits 1 only when tests fail or a half could not be measured.
//
//   node scripts/coverage.mjs [--frontend | --rust]
import { spawn, spawnSync } from "node:child_process";
import {
  copyFileSync,
  createWriteStream,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { stripVTControlCharacters } from "node:util";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const desktop = join(root, "apps", "desktop");
const out = join(root, "coverage");

const USAGE = "usage: node scripts/coverage.mjs [--frontend | --rust]";
const args = process.argv.slice(2);
if (args.includes("--help") || args.includes("-h")) {
  console.log(USAGE);
  process.exit(0);
}
if (args.length > 1 || args.some((a) => a !== "--frontend" && a !== "--rust")) {
  console.error(USAGE);
  process.exit(2);
}

const FRONTEND_INCLUDE = "src/**/*.{ts,svelte}";
const FRONTEND_EXCLUDE = ["src/**/*.d.ts", "src/lib/i18n/{en,es,pt-BR}.ts"];
const FRONTEND_EXCLUDED = /(\.d\.ts|\/src\/lib\/i18n\/(en|es|pt-BR)\.ts)$/;

const EXCLUDED = [
  "Frontend: tests (`apps/desktop/tests`), type declarations (`*.d.ts`) and the dictionaries `src/lib/i18n/{en,es,pt-BR}.ts`.",
  "Frontend: everything that is not `.ts` or `.svelte` (CSS, JSON including the generated license list, help articles, example programs) and everything outside `apps/desktop/src` (Vite and build scripts).",
  "Rust: `tests/`, `examples/`, `build.rs`, dependencies and code generated into the target directory.",
];

const posix = (path) => path.split(sep).join("/");
const rel = (path) => posix(relative(root, path));

function walk(dir, keep) {
  if (!existsSync(dir)) return [];
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) return walk(path, keep);
    return keep(path) ? [path] : [];
  });
}

/** Runs a command, shows its output and keeps a copy in `log`. */
function run(command, argv, { cwd = root, env = process.env, log }) {
  return new Promise((resolve) => {
    const file = createWriteStream(log);
    const child = spawn(command, argv, { cwd, env, stdio: ["ignore", "pipe", "pipe"] });
    for (const [from, to] of [
      [child.stdout, process.stdout],
      [child.stderr, process.stderr],
    ]) {
      from.on("data", (data) => {
        to.write(data);
        file.write(data);
      });
    }
    child.on("error", (error) => file.end(() => resolve({ ok: false, error: error.message })));
    child.on("close", (code) => file.end(() => resolve({ ok: code === 0 })));
  });
}

const failures = (log, pattern) => [
  ...new Set(
    stripVTControlCharacters(readFileSync(log, "utf8"))
      .split("\n")
      .filter((line) => pattern.test(line))
      .map((line) => line.trim()),
  ),
];

const metric = (covered, total) => ({ covered, total });

// ---------------------------------------------------------------------------------------- frontend

async function frontend() {
  const vitest = join(desktop, "node_modules", "vitest", "vitest.mjs");
  if (!existsSync(vitest) || !existsSync(join(desktop, "node_modules", "@vitest", "coverage-v8"))) {
    return { problem: "Vitest or its coverage provider is not installed. Run: cd apps/desktop && pnpm install" };
  }
  const reports = join(out, "frontend");
  rmSync(reports, { recursive: true, force: true });
  const log = join(out, "frontend-tests.log");
  const result = await run(
    process.execPath,
    [
      vitest,
      "run",
      // Instrumented code is slower: the slowest tests pass the default 5 s limit only without it.
      "--testTimeout=30000",
      "--coverage.enabled",
      "--coverage.provider=v8",
      `--coverage.include=${FRONTEND_INCLUDE}`,
      ...FRONTEND_EXCLUDE.map((glob) => `--coverage.exclude=${glob}`),
      "--coverage.reporter=json-summary",
      "--coverage.reporter=html",
      `--coverage.reportsDirectory=${reports}`,
      "--coverage.reportOnFailure",
    ],
    { cwd: desktop, log },
  );
  const summary = join(reports, "coverage-summary.json");
  if (!existsSync(summary)) return { problem: `Vitest wrote no coverage summary. See ${rel(log)}.` };

  const files = new Map();
  for (const [path, data] of Object.entries(JSON.parse(readFileSync(summary, "utf8")))) {
    if (path === "total") continue;
    files.set(rel(path), {
      lines: metric(data.lines.covered, data.lines.total),
      Statements: metric(data.statements.covered, data.statements.total),
      Functions: metric(data.functions.covered, data.functions.total),
      Branches: metric(data.branches.covered, data.branches.total),
    });
  }
  const sources = walk(join(desktop, "src"), (p) => /\.(ts|svelte)$/.test(p))
    .map(rel)
    .filter((p) => !FRONTEND_EXCLUDED.test(p));
  return {
    title: "Frontend (apps/desktop/src)",
    columns: ["Statements", "Functions", "Branches"],
    files,
    sources,
    failed: result.ok ? null : failures(log, /^\s*(FAIL|×) /),
    log: rel(log),
    html: "coverage/frontend/index.html",
    notes: [],
  };
}

// -------------------------------------------------------------------------------------------- Rust

const output = (command, argv) => {
  const result = spawnSync(command, argv, { cwd: root, encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
  return result.status === 0 ? result.stdout.trim() : null;
};

/** The `llvm-profdata` of the toolchain's LLVM tools, or the one named by `LLVM_PROFDATA`. */
function llvmProfdata() {
  if (process.env.LLVM_PROFDATA) return process.env.LLVM_PROFDATA;
  const sysroot = output("rustc", ["--print", "sysroot"]);
  const host = output("rustc", ["-vV"])?.match(/^host: (.+)$/m)?.[1];
  const exe = process.platform === "win32" ? ".exe" : "";
  return join(sysroot ?? "", "lib", "rustlib", host ?? "", "bin", `llvm-profdata${exe}`);
}

/** What is missing to measure Rust, with the command that provides it, or null. */
function rustProblem() {
  if (!output("cargo", ["llvm-cov", "--version"])) {
    return "cargo-llvm-cov is not installed. Run: cargo install --locked cargo-llvm-cov";
  }
  // Checked here because cargo-llvm-cov offers to install the component by itself.
  if (!existsSync(llvmProfdata())) {
    return "The LLVM tools are missing. Run: rustup component add llvm-tools-preview";
  }
  if (!existsSync(join(desktop, "dist", "index.html"))) {
    return "The Tauri crate needs the built interface. Run: cd apps/desktop && pnpm build";
  }
  return null;
}

async function rust() {
  const problem = rustProblem();
  if (problem) return { problem };
  const metadata = output("cargo", ["metadata", "--format-version", "1", "--no-deps"]);
  if (!metadata) return { problem: "`cargo metadata` failed." };
  const target = join(JSON.parse(metadata).target_directory, "llvm-cov-target");

  const reports = join(out, "rust");
  rmSync(reports, { recursive: true, force: true });
  const log = join(out, "rust-tests.log");
  // The script runner starts its child with no environment, so the child writes its profile to its
  // working directory, the temporary folder. Give the tests one of our own and collect them there.
  const temp = mkdtempSync(join(tmpdir(), "atlas-cov-"));
  const env = {
    ...process.env,
    TMPDIR: temp,
    TMP: temp,
    TEMP: temp,
    // Coverage does not need debug information, and it costs gigabytes.
    CARGO_PROFILE_DEV_DEBUG: process.env.CARGO_PROFILE_DEV_DEBUG ?? "0",
    CARGO_PROFILE_TEST_DEBUG: process.env.CARGO_PROFILE_TEST_DEBUG ?? "0",
  };
  const profdata = llvmProfdata();
  let result;
  let children = 0;
  let lost = 0;
  try {
    spawnSync("cargo", ["llvm-cov", "clean", "--workspace"], { cwd: root, env, stdio: "inherit" });
    result = await run("cargo", ["llvm-cov", "--workspace", "--no-report", "--no-fail-fast", "--locked"], {
      env,
      log,
    });
    mkdirSync(target, { recursive: true });
    for (const name of readdirSync(temp)) {
      if (!name.endsWith(".profraw")) continue;
      // A killed child leaves an empty or cut-off file, and one of those would stop the report.
      if (spawnSync(profdata, ["show", join(temp, name)], { stdio: "ignore" }).status === 0) {
        copyFileSync(join(temp, name), join(target, name));
        children += 1;
      } else {
        lost += 1;
      }
    }
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }

  mkdirSync(reports, { recursive: true });
  const summary = join(reports, "summary.json");
  const report = (argv) => spawnSync("cargo", ["llvm-cov", "report", ...argv], { cwd: root, env, stdio: "inherit" });
  if (report(["--json", "--summary-only", "--output-path", summary]).status !== 0) {
    return { problem: `The tests did not build or no profile was written. See ${rel(log)}.` };
  }
  const html = report(["--html", "--output-dir", reports]).status === 0;

  const files = new Map();
  for (const file of JSON.parse(readFileSync(summary, "utf8")).data[0].files) {
    const { lines, regions, functions } = file.summary;
    files.set(rel(file.filename), {
      lines: metric(lines.covered, lines.count),
      Regions: metric(regions.covered, regions.count),
      Functions: metric(functions.covered, functions.count),
    });
  }
  const members = JSON.parse(metadata).packages.map((p) => dirname(p.manifest_path));
  const sources = members.flatMap((dir) => walk(join(dir, "src"), (p) => p.endsWith(".rs")));
  // A test module in a file of its own, under `tests/`, is named by a `#[path]` and does not count.
  const inline = sources.filter((p) => /#\[cfg\((all\()?test\b.*\n(?!#\[path)/.test(readFileSync(p, "utf8"))).length;
  return {
    title: "Rust (crates/* and src-tauri)",
    columns: ["Regions", "Functions"],
    files,
    sources: sources.map(rel),
    failed: result.ok ? null : failures(log, /^(test .* \.\.\. FAILED|error(\[\w+\])?:)/),
    log: rel(log),
    html: html ? "coverage/rust/html/index.html" : null,
    notes: [
      `${inline} source files hold \`#[cfg(test)]\` code, which counts toward these percentages.`,
      `Script runner child processes: ${children} profiles collected, ${lost} empty or cut off and left out. A child that is killed records nothing, and the challenge judge kills its child when it is done with it.`,
      "Code for other operating systems is not compiled here and is not measured.",
    ],
  };
}

// ------------------------------------------------------------------------------------------ report

const percent = ({ covered, total }) => (total ? `${((100 * covered) / total).toFixed(1)}%` : "-");

function total(files, key) {
  let covered = 0;
  let count = 0;
  for (const file of files.values()) {
    covered += file[key].covered;
    count += file[key].total;
  }
  return metric(covered, count);
}

/** Files that have code and none of it ran, and files the tool reported no code for. */
function gaps({ files, sources }) {
  const uncovered = [];
  const noCode = [];
  for (const path of [...sources].sort()) {
    const lines = files.get(path)?.lines;
    if (!lines?.total) noCode.push(path);
    else if (lines.covered === 0) uncovered.push(path);
  }
  return { uncovered, noCode };
}

function grouped(paths) {
  const groups = new Map();
  for (const path of paths) {
    const dir = dirname(path);
    groups.set(dir, [...(groups.get(dir) ?? []), path.slice(dir.length + 1)]);
  }
  return [...groups].map(([dir, names]) => `- \`${dir}/\`: ${names.join(", ")}`);
}

const overall = (side) =>
  [`lines ${percent(total(side.files, "lines"))}`]
    .concat(side.columns.map((c) => `${c.toLowerCase()} ${percent(total(side.files, c))}`))
    .join(", ");

const rows = (side) =>
  [...side.files].sort(([a, x], [b, y]) => {
    const share = (f) => (f.lines.total ? f.lines.covered / f.lines.total : 2);
    return share(x) - share(y) || a.localeCompare(b);
  });

function markdown(sides) {
  const text = ["# Test coverage", "", "## Overall", ""];
  for (const [name, side] of sides) {
    if (side.problem) text.push(`- ${name}: **not measured**. ${side.problem}`);
    else {
      const lines = total(side.files, "lines");
      text.push(`- ${side.title}: **${overall(side)}** (${lines.covered} of ${lines.total} lines)`);
      if (side.failed) text.push(`  - **Tests failed**, so these numbers may be low. See \`${side.log}\`.`);
    }
  }
  const measured = sides.map(([, side]) => side).filter((side) => !side.problem);
  if (measured.length === 2) {
    const all = measured.map((side) => total(side.files, "lines"));
    const sum = metric(all[0].covered + all[1].covered, all[0].total + all[1].total);
    text.push(`- Both together: **lines ${percent(sum)}** (rough: the two tools count lines differently)`);
  }
  text.push("", "## Excluded", "", ...EXCLUDED.map((line) => `- ${line}`));

  for (const side of measured) {
    const { uncovered, noCode } = gaps(side);
    text.push("", `## ${side.title}`, "");
    if (side.html) text.push(`Line by line: \`${side.html}\``, "");
    text.push(...side.notes.map((note) => `- ${note}`));
    if (side.failed) text.push("", "### Test failures", "", ...side.failed.map((line) => `- \`${line}\``));
    text.push("", `### No coverage at all (${uncovered.length} files)`, "");
    text.push(...(uncovered.length ? grouped(uncovered) : ["None."]));
    text.push("", `### No executable code reported, or not compiled here (${noCode.length} files)`, "");
    text.push(...(noCode.length ? grouped(noCode) : ["None."]));
    text.push("", "### Per file, lowest first", "");
    text.push(`| File | Lines | ${side.columns.join(" | ")} |`);
    text.push(`| --- |${" ---: |".repeat(side.columns.length + 1)}`);
    for (const [path, file] of rows(side)) {
      text.push(`| \`${path}\` | ${percent(file.lines)} | ${side.columns.map((c) => percent(file[c])).join(" | ")} |`);
    }
  }
  return `${text.join("\n")}\n`;
}

function print(sides) {
  for (const [name, side] of sides) {
    if (side.problem) continue;
    console.log(`\n${name}: per file (line coverage, lowest first)`);
    for (const [path, file] of rows(side)) console.log(`${percent(file.lines).padStart(7)}  ${path}`);
    const { uncovered } = gaps(side);
    console.log(`\n${name}: ${uncovered.length} files with no coverage at all`);
    for (const path of uncovered) console.log(`  ${path}`);
  }
  console.log("\nOverall");
  for (const [name, side] of sides) {
    if (side.problem) console.log(`  ${name}: not measured. ${side.problem}`);
    else console.log(`  ${name}: ${overall(side)}${side.failed ? `  (TESTS FAILED, see ${side.log})` : ""}`);
  }
  console.log(`\nReport: ${rel(join(out, "report.md"))}`);
}

mkdirSync(out, { recursive: true });
const sides = [];
if (!args.includes("--rust")) sides.push(["Frontend", await frontend()]);
if (!args.includes("--frontend")) sides.push(["Rust", await rust()]);
writeFileSync(join(out, "report.md"), markdown(sides));
print(sides);
process.exitCode = sides.some(([, side]) => side.problem || side.failed) ? 1 : 0;
