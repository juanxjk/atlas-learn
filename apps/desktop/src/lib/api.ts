import { invoke } from "@tauri-apps/api/core";
import { messageOf } from "./errors";
import type { LinkName } from "./links";

export type Topic = {
  id: number;
  name: string;
  notes: number;
  cards: number;
  questions: number;
  challenges: number;
  code: number;
  due: number;
  /** Notes, cards and questions marked as learned, subtopics included. */
  learned: number;
  children: Topic[];
};

export type Choice = { text: string; correct: boolean; explanation?: string };

export type Difficulty = "easy" | "medium" | "hard";

export type Content =
  | { type: "note"; title: string; body: string; tags: string[] }
  | { type: "card"; front: string; back: string; tags: string[] }
  | { type: "multiple_choice"; prompt: string; options: Choice[]; tags: string[] }
  | { type: "challenge"; title: string; prompt: string; difficulty: Difficulty }
  /** The scene is left out of lists: `drawing` fetches it when the drawing opens. */
  | { type: "drawing"; title: string; tags: string[] }
  /** As listed: `codeItem` brings the file contents. */
  | { type: "code"; title: string; description: string; files: string[]; tags: string[] };

export type Drawing = { id: number; revision: number; title: string; scene: string };

export type CodeFile = { name: string; content: string };
export type CodeContent = { type: "code"; title: string; description: string; files: CodeFile[]; tags: string[] };
export type CodeItem = { id: number; revision: number; content: CodeContent };

/** The study items `updateItem` saves, beside code. Notes have their own call. */
export type Editable = Extract<Content, { type: "card" | "multiple_choice" }>;

/** One place of a phrase: which match it is (from 0) and the folded text around it. */
export type PhrasePlace = { nth: number; before: string; after: string };
/** One highlight to remove: the whole phrase, wherever it applies (`place` null), or one place of it. */
export type Removal = { norm: string; place: PhrasePlace | null };
/** What a removal took from a phrase, exactly, to put it back. `places` are the ones that went (all of them when `whole`). */
export type RemovedPhrase = { norm: string; shown: string; meaning: string; color: HighlightColor; at: number; places: PhrasePlace[]; whole: boolean };
/** The colors a highlight can have; the empty text is none. */
export const HIGHLIGHT_COLORS = ["yellow", "green", "blue", "pink", "orange", "purple"] as const;
export type HighlightColor = "" | (typeof HIGHLIGHT_COLORS)[number];
/** A phrase highlighted in a note: as selected, and the key it is kept under. `places` is empty when it is highlighted everywhere it appears. */
export type NotePhrase = {
  shown: string;
  norm: string;
  meaning: string;
  color: HighlightColor;
  places: PhrasePlace[];
};
/** A note with highlights on; `lang` is empty when it has no language. */
export type NoteHighlights = { item_id: number; lang: string };
export type Item = { id: number; revision: number; content: Content; learned_at: number | null };
/** What a review would serve now, and the learned items it leaves out. */
export type Pool = { available: number; learned_excluded: number };
export type ShownOption = { index: number; text: string };

export type Prompt =
  | { kind: "card"; id: number; front: string; back: string; learned: boolean }
  | { kind: "multiple_choice"; id: number; prompt: string; options: ShownOption[]; learned: boolean };

export type Feedback = { correct: boolean; correct_index: number; explanation: string | null };
export type Exam = { id: number; requested: number; questions: { prompt: string; options: ShownOption[] }[] };
export type ExamResult = {
  correct: number;
  total: number;
  percent: number;
  review: { prompt: string; options: Choice[]; chosen: number | null; correct: boolean }[];
};
export type PromptScope = "all" | "notes" | "cards" | "multiple_choice" | "challenges" | "code";
/** What AI agents may do in a profile; the user sets each switch in Settings. */
export interface AgentAccess {
  read: boolean;
  write: boolean;
}
/** An import made by an AI agent that can still be undone. */
export interface AgentBatch {
  id: number;
  source: string;
  created_at: number;
  added: number;
  updated: number;
}
/** What an undo did: items removed, items put back, and items left because you used or changed them. */
export interface UndoReport {
  removed: number;
  restored: number;
  kept: number;
}

export type PromptLanguage = { preset: "en" | "pt-BR" | "es" } | { other: string };
/** The command and settings entry that connect an AI agent to the open profile. */
export interface AgentSetup {
  profile: string;
  claude: string;
  config: string;
}

/** What `import_prompt` takes. Everything but the scope is optional; null leaves it out. */
export type PromptOptions = {
  scope: PromptScope;
  /** What the AI turns into content. Required: the core refuses a blank one. */
  material: string;
  /** A text to study from, or a subject for the AI to cover. The core assumes a text when it is left out. */
  kind?: "text" | "subject";
  language?: PromptLanguage | null;
  topic?: string[] | null;
  quantity?: number | null;
  difficulty?: "easy" | "medium" | "hard" | null;
  /** Challenges only: null means both languages. */
  starters?: "lua" | "javascript" | null;
};
export type ImportReport = { added: number; updated: number; unchanged: number; duplicates: number };
/** What a public GitHub repository holds, shown before anything is saved. */
export type StudyPreview = {
  /** Names this preview; `githubImport` takes only this. */
  token: string;
  /** `owner/repo`, rebuilt from the checked link. */
  repo: string;
  name: string;
  description: string | null;
  language: string | null;
  files: number;
  topics: string[];
  topics_total: number;
  items: number;
  notes: number;
  cards: number;
  questions: number;
  challenges: number;
  code_files: number;
  drawings: number;
};
export type ExportedStudy = { folder: string; files: number; items: number };
export type ImportedStudy = { id: string; name: string };
export type MergeReport = { items_moved: number; renamed_keys: string[] };
export type Outcome = { output: string; error: string | null; truncated: boolean };
export type Language = "lua" | "javascript";
export type ChallengeSummary = {
  id: number;
  title: string;
  difficulty: Difficulty;
  tags: string[];
  topic: string;
  solved: boolean;
  shipped: boolean;
};
export type Challenge = ChallengeSummary & {
  revision: number;
  prompt: string;
  function: string;
  starter: Partial<Record<Language, string>>;
  any_order: boolean;
  examples: { args: string[]; expected: string }[];
  hidden: number;
};
export type TestStatus = "passed" | "failed" | "error" | "timed_out" | "not_run";
export type TestReport = {
  status: TestStatus;
  hidden: boolean;
  ms: number | null;
  args: string[] | null;
  expected: string | null;
  got: string | null;
  output: string;
  error: string | null;
};
export type ChallengeRun = {
  tests: TestReport[];
  passed: number;
  total_ms: number;
  error: string | null;
  truncated: boolean;
  unsaved: string | null;
};
/** `folder` is the profile's own folder; `null` means its place in the data root. */
export type Profile = { id: string; name: string; folder: string | null; location: string };
/** `active` is `null` when no profile could be opened. */
/** `root` is where a new profile is kept unless another folder is chosen. */
export type ProfileList = { active: string | null; default: string; root: string; profiles: Profile[]; warning: string | null };
export type Figures = {
  topics: number;
  notes: number;
  cards: number;
  questions: number;
  last_studied: number | null;
};
export type ProfileStats = { id: string; figures: Figures | null; available: boolean };
export type Failure = { message: string; details: string[] };

/** Data calls for one profile. The backend refuses them once another is open. */
export const apiFor = (profile: string) => ({
  topics: () => invoke<Topic[]>("topics", { profile }),
  createTopic: (parent: number | null, name: string) => invoke<number>("create_topic", { profile, parent, name }),
  renameTopic: (id: number, name: string) => invoke<void>("rename_topic", { profile, id, name }),
  moveTopic: (id: number, parent: number | null) => invoke<void>("move_topic", { profile, id, parent }),
  mergeTopic: (source: number, target: number) =>
    invoke<MergeReport>("merge_topic", { profile, source, target }),
  deleteTopic: (id: number, destination: number | null) =>
    invoke<MergeReport>("delete_topic", { profile, id, destination }),
  items: (topic: number) => invoke<Item[]>("items", { profile, topic }),
  drill: (topic: number, includeLearned = false) =>
    invoke<Prompt[]>("drill", { profile, topic, includeLearned }),
  drillPool: (topic: number) => invoke<Pool>("drill_pool", { profile, topic }),
  setLearned: (ids: number[], learned: boolean) => invoke<void>("set_learned", { profile, ids, learned }),
  notePhrases: (itemId: number) => invoke<NotePhrase[]>("note_phrases", { profile, itemId }),
  /** Highlights the phrases everywhere they appear, or removes them with `mark` false. */
  setNotePhrases: (itemId: number, phrases: string[], mark: boolean) =>
    invoke<void>("set_note_phrases", { profile, itemId, phrases, mark }),
  /** Sets the translations of several marked phrases at once, all or none (500 at most). */
  setPhraseMeanings: (itemId: number, meanings: { norm: string; meaning: string }[]) =>
    invoke<void>("set_phrase_meanings", { profile, itemId, meanings }),
  setPhraseMeaning: (itemId: number, norm: string, meaning: string) =>
    invoke<void>("set_phrase_meaning", { profile, itemId, norm, meaning }),
  setPhraseColor: (itemId: number, norm: string, color: HighlightColor) =>
    invoke<void>("set_phrase_color", { profile, itemId, norm, color }),
  setPhraseColors: (itemId: number, norms: string[], color: HighlightColor) =>
    invoke<void>("set_phrase_colors", { profile, itemId, norms, color }),
  /** Brings stored places up to date after the text was edited. */
  reanchorPlaces: (itemId: number, updates: { norm: string; old: PhrasePlace; new: PhrasePlace }[]) =>
    invoke<void>("reanchor_places", { profile, itemId, updates }),
  /** Changes the text of a highlight, keeping its note, color and places. */
  renamePhrase: (itemId: number, norm: string, newText: string) =>
    invoke<void>("rename_phrase", { profile, itemId, norm, newText }),
  /** Removes many highlights at once, all or none, and returns what went. */
  removeHighlights: (itemId: number, items: Removal[]) => invoke<RemovedPhrase[]>("remove_highlights", { profile, itemId, items }),
  /** Puts back what `removeHighlights` returned, as far as the note still allows. */
  restorePhrases: (itemId: number, removed: RemovedPhrase[]) =>
    invoke<{ restored: number; skipped: number }>("restore_phrases", { profile, itemId, removed }),
  /** Highlights one place of a phrase only. */
  addPhrasePlace: (itemId: number, phrase: string, place: PhrasePlace) =>
    invoke<void>("add_phrase_place", { profile, itemId, phrase, place }),
  removePhrasePlace: (itemId: number, norm: string, place: PhrasePlace) =>
    invoke<void>("remove_phrase_place", { profile, itemId, norm, place }),
  /** `null`: everywhere the phrase appears; a place: that one only. */
  setPhraseScope: (itemId: number, norm: string, place: PhrasePlace | null) =>
    invoke<void>("set_phrase_scope", { profile, itemId, norm, place }),
  /** The notes among `itemIds` with highlights on, and their language ('' when none). */
  noteHighlightsOf: (itemIds: number[]) => invoke<NoteHighlights[]>("note_highlights_of", { profile, itemIds }),
  /** `null` when highlights are off, '' when on without a language. */
  noteHighlights: (itemId: number) => invoke<string | null>("note_highlights", { profile, itemId }),
  /** `null` switches highlights off, '' on without a language. */
  setNoteHighlights: (itemId: number, lang: string | null) =>
    invoke<void>("set_note_highlights", { profile, itemId, lang }),
  answerCard: (id: number, remembered: boolean, ms: number) =>
    invoke<void>("answer_card", { profile, id, remembered, ms }),
  answerChoice: (id: number, chosen: number, guessed: boolean, ms: number) =>
    invoke<Feedback>("answer_choice", { profile, id, chosen, guessed, ms }),
  startExam: (topics: number[], count: number, includeLearned = false) =>
    invoke<Exam>("start_exam", { profile, topics, count, includeLearned }),
  examPool: (topics: number[]) => invoke<Pool>("exam_pool", { profile, topics }),
  submitExam: (exam: number, answers: (number | null)[]) =>
    invoke<ExamResult>("submit_exam", { profile, exam, answers }),
  /** Writes this profile's own content as a repository folder, in a folder the user picks. Null if cancelled. */
  exportStudy: (title: string) => invoke<ExportedStudy | null>("export_study", { profile, title }),
  importContent: (json: string, createTopics: boolean, updateExisting: boolean) =>
    invoke<ImportReport>("import_content", {
      profile,
      json,
      options: { create_topics: createTopics, update_existing: updateExisting },
    }),
  createNote: (topic: number, title: string, body: string, tags: string[]) =>
    invoke<number>("create_note", { profile, topic, title, body, tags }),
  updateNote: (id: number, revision: number, title: string, body: string, tags: string[]) =>
    invoke<number>("update_note", { profile, id, revision, title, body, tags }),
  createDrawing: (topic: number, title: string, scene: string) =>
    invoke<number>("create_drawing", { profile, topic, title, scene }),
  importExcalidraw: (topic: number, title: string, file: string) =>
    invoke<number>("import_excalidraw", { profile, topic, title, file }),
  drawing: (id: number) => invoke<Drawing>("drawing", { profile, id }),
  updateDrawing: (id: number, revision: number, title: string, scene: string) =>
    invoke<number>("update_drawing", { profile, id, revision, title, scene }),
  updateItem: (id: number, revision: number, item: Editable | CodeContent) =>
    invoke<number>("update_item", { profile, id, revision, item }),
  codeItem: (id: number) => invoke<CodeItem>("code_item", { profile, id }),
  createCode: (topic: number, item: CodeContent) => invoke<number>("create_code", { profile, topic, item }),
  challenges: () => invoke<ChallengeSummary[]>("challenges", { profile }),
  challenge: (id: number) => invoke<Challenge>("challenge", { profile, id }),
  addExampleChallenges: () => invoke<number>("add_example_challenges", { profile }),
  /** Runs the user's code: call only from a Run or Submit button. */
  runChallenge: (id: number, revision: number, language: Language, source: string, submit: boolean) =>
    invoke<ChallengeRun>("run_challenge", { profile, id, revision, language, source, submit }),
});

export type Api = ReturnType<typeof apiFor>;

// Scripts touch no profile data, so these are not bound to one.
export const runnerApi = {
  run: (language: Language, source: string) =>
    invoke<Outcome>("run_script", { language, source }),
  stop: () => invoke<void>("stop_script"),
};

export const profilesApi = {
  list: () => invoke<ProfileList>("profiles"),
  stats: () => invoke<ProfileStats[]>("profile_stats"),
  /** `folder` of `null` keeps the profile in the app's own place; otherwise it lives in that folder. */
  create: (name: string, folder: string | null = null) => invoke<string>("create_profile", { name, folder }),
  /** Lists a folder that already holds a profile. */
  addFolder: (folder: string) => invoke<string>("add_profile_folder", { folder }),
  /** The profile that opens at start. */
  setDefault: (id: string) => invoke<void>("set_default_profile", { id }),
  /** Takes a profile off the list; its files stay. */
  forget: (id: string) => invoke<void>("forget_profile", { id }),
  rename: (id: string, name: string) => invoke<void>("rename_profile", { id, name }),
  switch: (id: string) => invoke<void>("switch_profile", { id }),
};

export const foldersApi = {
  /** The system folder dialog. `null` when it is cancelled. */
  pick: (title: string) => invoke<string | null>("pick_folder", { title }),
  /** The folder an earlier build was set to use, shown once. */
  oldDataFolder: () => invoke<string | null>("old_data_folder"),
};

export const appApi = {
  /** The version the app was built with: `M.m.p`, plus `+<commit>` on a development build. */
  version: () => invoke<string>("app_version"),
  openLink: (link: LinkName) => invoke<void>("open_link", { link }),
  /** The instructions to give an AI agent, for the choices made on the Import screen. */
  importPrompt: (options: PromptOptions) => invoke<string>("import_prompt", { options }),
  /** Downloads a public GitHub repository and checks it. Nothing is saved. */
  githubPreview: (link: string) => invoke<StudyPreview>("github_preview", { link }),
  /** Makes the previewed study a new profile. It takes only the token of the preview. */
  githubImport: (token: string) => invoke<ImportedStudy>("github_import", { token }),
  githubCancel: () => invoke<void>("github_cancel"),
  /** How to connect an AI agent (MCP) to the open profile. */
  agentSetup: (profile: string) => invoke<AgentSetup>("agent_setup", { profile }),
  agentAccess: (profile: string) => invoke<AgentAccess>("agent_access", { profile }),
  /** Leave a switch out (null) to keep it as it is. */
  setAgentAccess: (profile: string, read: boolean | null, write: boolean | null) =>
    invoke<AgentAccess>("set_agent_access", { profile, read, write }),
  agentBatches: (profile: string) => invoke<AgentBatch[]>("agent_batches", { profile }),
  undoBatch: (profile: string, batch: number) =>
    invoke<UndoReport>("undo_batch", { profile, batch }),
};

export const appVersion = appApi.version;

export const failure = (e: unknown): Failure =>
  typeof e === "object" && e !== null && "message" in e
    ? { details: [], ...(e as { message: string; details?: string[] }), message: messageOf(e as { message: string }) }
    : { message: String(e), details: [] };
