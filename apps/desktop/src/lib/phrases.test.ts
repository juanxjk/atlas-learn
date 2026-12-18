import { describe, expect, it } from 'vitest'
import { analyze, compilePhrases, coverage, findMatches, matchKey, storedForm, tokenize } from './phrases'

const found = (text: string, phrases: string[], lang = 'en') =>
  findMatches(text, phrases, lang).map((m) => text.slice(m.start, m.end))

describe('storedForm', () => {
  it('keeps NFC, trims and drops edge punctuation', () => {
    expect(storedForm('  word,  ')).toBe('word')
    expect(storedForm('«bom dia!»')).toBe('bom dia')
    expect(storedForm('a  b')).toBe('a b')
    expect(storedForm('é')).toBe('é')
  })
  it('returns empty when nothing is left', () => {
    expect(storedForm('')).toBe('')
    expect(storedForm(' ,.; ')).toBe('')
    expect(storedForm('​­')).toBe('')
  })
})

describe('matchKey', () => {
  it('ignores case, typographic marks and invisible characters', () => {
    expect(matchKey('Don’t')).toBe("don't")
    expect(matchKey('Donʼt')).toBe("don't")
    expect(matchKey('E‑mail')).toBe('e-mail')
    expect(matchKey('co­op​era')).toBe('coopera')
    expect(matchKey('word,')).toBe('word')
  })
  it('folds NFKC forms', () => {
    expect(matchKey('ＡＢＣ')).toBe('abc')
  })
  it('keeps accents', () => {
    expect(matchKey('avó')).not.toBe(matchKey('avô'))
  })
})

describe('matching', () => {
  it('is case-insensitive and whole word', () => {
    expect(found('The Cat sat. Concatenate cats.', ['cat'])).toEqual(['Cat'])
  })
  it('is accent-sensitive', () => {
    expect(found('minha avó e meu avô', ['avó'])).toEqual(['avó'])
    expect(found('minha avó e meu avô', ['avô'])).toEqual(['avô'])
  })
  it('matches an accent written in either Unicode form', () => {
    expect(found('minha avó', ['avó'])).toEqual(['avó'])
  })
  it('ignores a comma in the selection and in the text', () => {
    expect(found('Hello, world', ['hello,'])).toEqual(['Hello'])
  })
  it('handles apostrophes', () => {
    expect(found("I don't know", ["don't"])).toEqual(["don't"])
    expect(found('I don’t know', ["don't"])).toEqual(['don’t'])
    expect(found("Voici l'homme.", ["l'homme"], 'fr')).toEqual(["l'homme"])
    expect(found('Voici l’homme.', ["L'Homme"], 'fr')).toEqual(['l’homme'])
  })
  it('handles hyphens', () => {
    expect(found('Send an e-mail now', ['e-mail'])).toEqual(['e-mail'])
    expect(found('Send an E‑mail now', ['e‐mail'])).toEqual(['E‑mail'])
  })
  it('matches several words and does not cross a clause break', () => {
    expect(found('Good morning, all', ['good morning'])).toEqual(['Good morning'])
    expect(found('Good, morning', ['good morning'])).toEqual([])
    expect(found('see e.g. this', ['e.g.'])).toEqual(['e.g'])
  })
  it('reports every occurrence and overlapping phrases', () => {
    const text = 'one two three one two'
    expect(found(text, ['one two', 'two three'])).toEqual(['one two', 'two three', 'one two'])
    expect(findMatches(text, ['one', 'one two'])[0].phrase).toBe('one two')
  })
  it('ignores empty phrases and ones that normalize to empty', () => {
    expect(found('some text', ['', '  ', ',', '​'])).toEqual([])
  })
  it('follows the language for case: Turkish dotted and dotless i', () => {
    expect(found('IŞIK yandı', ['ışık'], 'tr')).toEqual(['IŞIK'])
    expect(found('IŞIK yandı', ['ışık'], 'en')).toEqual([])
    expect(found('İstanbul', ['istanbul'], 'tr')).toEqual(['İstanbul'])
  })
  it('falls back to a valid language when the tag is bad', () => {
    expect(found('Hello there', ['hello'], 'not a tag!!')).toEqual(['Hello'])
  })
})

describe('tokenize', () => {
  it('returns ranges into the original text', () => {
    const text = 'Hello, wörld'
    for (const t of tokenize(text)) expect(matchKey(text.slice(t.start, t.end))).toBe(t.key)
  })
  it('works without Intl.Segmenter', () => {
    const original = Intl.Segmenter
    const intl = Intl as { Segmenter?: unknown }
    intl.Segmenter = undefined
    try {
      expect(tokenize('Hello, wörld!').map((t) => t.key)).toEqual(['hello', 'wörld'])
      expect(found('Hello, wörld!', ['wörld'])).toEqual(['wörld'])
    } finally {
      intl.Segmenter = original
    }
  })
})

describe('coverage', () => {
  it('counts known words over all words', () => {
    expect(coverage('the cat and the dog', ['the', 'cat'])).toEqual({ covered: 3, total: 5 })
  })
  it('counts words under overlapping phrases once', () => {
    expect(coverage('one two three four', ['one two', 'two three', 'two'])).toEqual({
      covered: 3,
      total: 4,
    })
  })
  it('lists the matches that are kept, and counts only those', () => {
    const matcher = compilePhrases(['one two', 'two three', 'four'])
    const all = analyze('one two three four', matcher)
    expect(all.coverage).toEqual({ covered: 4, total: 4 })
    const kept = analyze('one two three four', matcher, (m) => m.phrase !== 'two three')
    expect(kept.matches.map((m) => m.phrase)).toEqual(['one two', 'four'])
    expect(kept.coverage).toEqual({ covered: 3, total: 4 })
  })
  it('is zero for no phrases or no text', () => {
    expect(coverage('a b', [])).toEqual({ covered: 0, total: 2 })
    expect(coverage('', ['a'])).toEqual({ covered: 0, total: 0 })
  })
})

const withoutSegmenter = <T>(run: () => T): T => {
  const intl = Intl as { Segmenter?: unknown }
  const original = intl.Segmenter
  intl.Segmenter = undefined
  try {
    return run()
  } finally {
    intl.Segmenter = original
  }
}

describe('Chinese, Japanese and Korean', () => {
  it('matches an exact character sequence, even inside a longer word', () => {
    expect(found('我在学校学习', ['学习'], 'zh')).toEqual(['学习'])
    expect(found('我在学校学习', ['学'], 'zh')).toEqual(['学', '学'])
    expect(found('我在学校学习', ['习学'], 'zh')).toEqual([])
  })
  it('matches kana and Hangul', () => {
    expect(found('これはペンです', ['ペン'], 'ja')).toEqual(['ペン'])
    expect(found('これはペンです', ['ぺん'], 'ja')).toEqual([])
    expect(found('저는 학생입니다', ['학생'], 'ko')).toEqual(['학생'])
  })
  it('folds full-width and half-width forms', () => {
    expect(found('ｶﾞｲﾄﾞ です', ['ガイド'], 'ja')).toEqual(['ｶﾞｲﾄﾞ'])
    expect(found('ガイド です', ['ｶﾞｲﾄﾞ'], 'ja')).toEqual(['ガイド'])
    expect(found('Ｈｅｌｌｏ 世界', ['hello'])).toEqual(['Ｈｅｌｌｏ'])
    expect(found('㌔ です', ['キロ'], 'ja')).toEqual(['㌔'])
  })
  it('keeps the prolonged sound mark with its word', () => {
    expect(found('コーヒーを飲む', ['コーヒー'], 'ja')).toEqual(['コーヒー'])
  })
  it('does not match across punctuation', () => {
    expect(found('今日、天気', ['今日天気'], 'ja')).toEqual([])
    expect(found('今日、天気', ['今日'], 'ja')).toEqual(['今日'])
  })
  it('ignores a CJK selection that is only punctuation', () => {
    expect(found('今日、天気', ['、', '。'], 'ja')).toEqual([])
    expect(storedForm('「今日」')).toBe('今日')
  })
  it('counts characters for CJK and words for spaced text, each once', () => {
    // 今日は = 3 characters, "weather" and "is" = 2 words, 天気 = 2 characters
    const text = '今日は weather is 天気'
    expect(coverage(text, [], 'ja')).toEqual({ covered: 0, total: 7 })
    expect(coverage(text, ['今日'], 'ja')).toEqual({ covered: 2, total: 7 })
    expect(coverage(text, ['今日', '日は', 'weather', 'weather is'], 'ja')).toEqual({
      covered: 5,
      total: 7,
    })
  })
  it('matches spaced phrases and CJK phrases in the same text', () => {
    const text = 'I like 寿司 and sushi.'
    expect(found(text, ['寿司', 'sushi', 'like 寿司'], 'ja')).toEqual(['like 寿司', '寿司', 'sushi'])
  })
  it('gives the same result when Intl.Segmenter is missing', () => {
    const text = '私は東京に住んでいます。 I live in Tokyo. 서울에 갑니다'
    const phrases = ['東京', '住んで', 'live in', '서울', '갑니다']
    const flat = (lang: string) => ({
      tokens: tokenize(text, lang).filter((t) => /[^\x00-\x7f]/.test(t.key)),
      matches: findMatches(text, phrases.filter((p) => /[^\x00-\x7f]/.test(p)), lang),
      cov: coverage('私は東京に住んでいます。', phrases, lang),
    })
    expect(withoutSegmenter(() => flat('ja'))).toEqual(flat('ja'))
  })
})

describe('cost', () => {
  it('trims long runs of punctuation in linear time', () => {
    const run = '-'.repeat(100_000) + 'a' + '.'.repeat(100_000)
    const started = performance.now()
    expect(storedForm(run)).toBe('a')
    expect(matchKey(run)).toBe('a')
    expect(performance.now() - started).toBeLessThan(1000)
  })

  it('trims punctuation outside the basic plane from both ends', () => {
    expect(storedForm('\u{1F600} word \u{1F600}')).toBe('word')
    expect(storedForm('\u{20BB7}\u{1F600}')).toBe('\u{20BB7}')
  })

  it('finds the same with a prepared list as with a plain one', () => {
    const text = 'The house is near the old house. New York is big.'
    const phrases = ['house', 'new york', 'york', 'missing']
    const prepared = analyze(text, compilePhrases(phrases))
    expect(prepared.matches).toEqual(findMatches(text, phrases))
    expect(prepared.coverage).toEqual(coverage(text, phrases))
  })

  it('searches many texts with a long list without preparing it again each time', () => {
    const phrases = Array.from({ length: 2000 }, (_, n) => `word${n} other`)
    const matcher = compilePhrases(phrases)
    const started = performance.now()
    for (let n = 0; n < 300; n++) analyze('some plain text of a paragraph that has nothing to find here', matcher)
    expect(performance.now() - started).toBeLessThan(2000)
  })
})
