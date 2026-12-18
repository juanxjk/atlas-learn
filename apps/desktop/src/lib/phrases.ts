// Matching of learned phrases in a note's text. Pure functions, no DOM.
//
// Phrases are stored as the user selected them (NFC, see `storedForm`) and are
// matched through a folded key (`matchKey`), so case, full-width forms,
// typographic apostrophes and hyphens do not matter, while accents do
// ("avó" is not "avô"). Matching is by whole word: both sides are cut into
// tokens and a phrase matches a run of consecutive tokens.

/** A word of the text: folded key and its range in the original string. */
export interface Token {
  key: string
  start: number
  end: number
}

/** A place where a phrase was found; `first` and `last` index the tokens. */
export interface Match {
  phrase: string
  start: number
  end: number
  first: number
  last: number
}

/** One place of a phrase: which match it is (from 0, in reading order) and the folded text around it. Same shape as in `api.ts`. */
export interface Place {
  nth: number
  before: string
  after: string
}

/** Units of the text covered by matches, over all units (each counted once). */
export interface Coverage {
  covered: number
  total: number
}

// Same list as `format::invisible` in crates/core.
const INVISIBLE =
  /[­؀-؅؜۝܏࢐࢑࣢᠎​-‏‪-‮⁠-⁤⁦-⁯﻿￹-￻\u{110bd}\u{110cd}\u{13430}-\u{1343f}\u{1bca0}-\u{1bca3}\u{1d173}-\u{1d17a}\u{e0001}\u{e0020}-\u{e007f}]/gu
const KEPT = /[\p{L}\p{N}\p{M}]/u

/**
 * Cuts everything that is not a letter, number or mark off both ends. A loop, not a regular
 * expression: `[^…]+$` backtracks on a long run of punctuation, and a selection can be a whole note.
 */
function trimEdges(text: string): string {
  let start = 0
  while (start < text.length) {
    const code = text.codePointAt(start)!
    if (KEPT.test(String.fromCodePoint(code))) break
    start += code > 0xffff ? 2 : 1
  }
  let end = text.length
  while (end > start) {
    const pair = end - 2 >= start && text.charCodeAt(end - 2) >= 0xd800 && text.charCodeAt(end - 2) <= 0xdbff
    const code = text.codePointAt(pair ? end - 2 : end - 1)!
    if (KEPT.test(String.fromCodePoint(code))) break
    end -= pair ? 2 : 1
  }
  return text.slice(start, end)
}

function lower(text: string, lang: string): string {
  try {
    return text.toLocaleLowerCase(lang)
  } catch {
    return text.toLowerCase()
  }
}

/** Folds text for comparison, without touching edges or spacing. */
function fold(text: string, lang: string): string {
  const plain = text.replace(INVISIBLE, '').normalize('NFKC')
  return lower(plain, lang)
    .replace(/[’ʼ]/g, "'")
    .replace(/[‐‑]/g, '-')
    .replace(/ /g, ' ')
}

/** The form a phrase is stored in: NFC, one-space spacing, no edge punctuation. Empty if nothing is left. */
export function storedForm(selection: string): string {
  return trimEdges(
    selection
      .replace(INVISIBLE, '')
      .normalize('NFC')
      .replace(/[\s ]+/g, ' ')
      .trim(),
  )
}

/** The key two spellings of a word share: folded, lowercased for `lang`, edge punctuation stripped. */
export function matchKey(text: string, lang = 'en'): string {
  return trimEdges(fold(text, lang).replace(/\s+/g, ' ').trim())
}

function segmenter(lang: string): Intl.Segmenter | null {
  if (typeof Intl === 'undefined' || typeof Intl.Segmenter !== 'function') return null
  try {
    return new Intl.Segmenter(lang, { granularity: 'word' })
  } catch {
    return new Intl.Segmenter('en', { granularity: 'word' })
  }
}

const segmenters = new Map<string, Intl.Segmenter | null>()

function wordSegmenter(lang: string): Intl.Segmenter | null {
  // Looked up on every call so a missing Intl.Segmenter is noticed at once.
  if (typeof Intl === 'undefined' || typeof Intl.Segmenter !== 'function') return null
  let found = segmenters.get(lang)
  if (!found) {
    found = segmenter(lang)
    segmenters.set(lang, found)
  }
  return found
}

// Han, kana and Hangul have no spaces between words and no word list is the
// same on every platform, so each character is a unit and Intl.Segmenter is
// never used for them. The prolonged sound mark and half-width voicing marks
// belong to the character before them.
const CJK = /[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Hangul}\u30fc\uff70]/u
const ATTACHED = /[\p{M}\uff9e\uff9f]/u

/** Splits text into runs of CJK characters and runs of anything else, with their offsets. */
function runs(text: string): { cjk: boolean; start: number; end: number }[] {
  const out: { cjk: boolean; start: number; end: number }[] = []
  let at = 0
  for (const ch of text) {
    const cjk =
      CJK.test(ch) || (out.length > 0 && out[out.length - 1].cjk && ATTACHED.test(ch))
    const last = out[out.length - 1]
    if (last && last.cjk === cjk) last.end = at + ch.length
    else out.push({ cjk, start: at, end: at + ch.length })
    at += ch.length
  }
  return out
}

/** Characters of a CJK run: a base character with the marks that follow it. */
function clusters(run: string): string[] {
  const out: string[] = []
  for (const ch of run) {
    if (out.length > 0 && ATTACHED.test(ch)) out[out.length - 1] += ch
    else out.push(ch)
  }
  return out
}

/**
 * Cuts text into units: one per CJK character (after NFKC folding, so a
 * compatibility character such as a square katakana word gives several units
 * over the same range), and words from Intl.Segmenter (or whitespace when it is
 * missing) for the rest.
 */
export function tokenize(text: string, lang = 'en'): Token[] {
  const out: Token[] = []
  const word = (raw: string, start: number) => {
    const key = matchKey(raw, lang)
    if (key) out.push({ key, start, end: start + raw.length })
  }
  const seg = wordSegmenter(lang)
  for (const run of runs(text)) {
    const part = text.slice(run.start, run.end)
    if (run.cjk) {
      let at = run.start
      for (const c of clusters(part)) {
        for (const folded of fold(c, lang)) out.push({ key: folded, start: at, end: at + c.length })
        at += c.length
      }
    } else if (seg) {
      for (const s of seg.segment(part)) {
        if (s.isWordLike) word(s.segment, run.start + s.index)
      }
    } else {
      for (const m of part.matchAll(/\S+/gu)) {
        const lead = m[0].match(/^[^\p{L}\p{N}\p{M}]*/u)![0].length
        word(trimEdges(m[0]), run.start + m.index + lead)
      }
    }
  }
  return out
}

/** What may sit between two words of one phrase without breaking it. */
function plainGap(gap: string): boolean {
  return /^[\s'\-]*$/u.test(gap)
}

function gapKey(gap: string, lang: string): string {
  return fold(gap, lang).replace(/\s+/g, ' ')
}

function sameGap(textGap: string, phraseGap: string, lang: string): boolean {
  const a = gapKey(textGap, lang)
  const b = gapKey(phraseGap, lang)
  return a === b || (plainGap(a) && plainGap(b))
}

interface Compiled {
  phrase: string
  keys: string[]
  gaps: string[]
}

function compile(phrase: string, lang: string): Compiled | null {
  const shown = storedForm(phrase)
  const tokens = tokenize(shown, lang)
  if (tokens.length === 0) return null
  const gaps = tokens.slice(1).map((t, i) => shown.slice(tokens[i].end, t.start))
  return { phrase, keys: tokens.map((t) => t.key), gaps }
}

/** Phrases ready to be looked for, so a long list is prepared once however many texts are searched. */
export interface Matcher {
  lang: string
  byFirst: Map<string, Compiled[]>
}

/** Prepares the phrases for `analyze`. Phrases with nothing to match are left out. */
export function compilePhrases(phrases: string[], lang = 'en'): Matcher {
  const byFirst = new Map<string, Compiled[]>()
  for (const phrase of phrases) {
    const c = compile(phrase, lang)
    if (!c) continue
    const list = byFirst.get(c.keys[0])
    if (list) list.push(c)
    else byFirst.set(c.keys[0], [c])
  }
  return { lang, byFirst }
}

function scan(text: string, { lang, byFirst }: Matcher) {
  const tokens = tokenize(text, lang)
  const matches: Match[] = []
  tokens.forEach((token, at) => {
    for (const c of byFirst.get(token.key) ?? []) {
      const last = at + c.keys.length - 1
      if (last >= tokens.length) continue
      let ok = true
      for (let i = 1; i < c.keys.length && ok; i++) {
        const t = tokens[at + i]
        ok =
          t.key === c.keys[i] &&
          sameGap(text.slice(tokens[at + i - 1].end, t.start), c.gaps[i - 1], lang)
      }
      if (ok) {
        matches.push({ phrase: c.phrase, start: token.start, end: tokens[last].end, first: at, last })
      }
    }
  })
  matches.sort((a, b) => a.start - b.start || b.end - a.end)
  return { tokens, matches }
}

function covering(tokens: Token[], matches: Match[]): Coverage {
  const covered = new Array<boolean>(tokens.length).fill(false)
  for (const m of matches) {
    for (let i = m.first; i <= m.last; i++) covered[i] = true
  }
  return { covered: covered.filter(Boolean).length, total: tokens.length }
}

/**
 * The matches in a text and how much of it they cover, from one pass over the text. With `keep`, a
 * match it refuses is neither listed nor counted.
 */
export function analyze(
  text: string,
  matcher: Matcher,
  keep?: (match: Match) => boolean,
): { matches: Match[]; coverage: Coverage } {
  const { tokens, matches } = scan(text, matcher)
  // With `keep`, a match it refuses is neither listed nor counted: a phrase marked in one place only.
  const kept = keep ? matches.filter(keep) : matches
  return { matches: kept, coverage: covering(tokens, kept) }
}

/** Every place a phrase occurs in the text, overlapping ones included, in text order (longest first on a tie). */
export function findMatches(text: string, phrases: string[], lang = 'en'): Match[] {
  return scan(text, compilePhrases(phrases, lang)).matches
}

/** How many of the text's units (words, or characters for Chinese, Japanese and Korean) lie inside a match. A word covered by several phrases counts once. */
export function coverage(text: string, phrases: string[], lang = 'en'): Coverage {
  return analyze(text, compilePhrases(phrases, lang)).coverage
}
