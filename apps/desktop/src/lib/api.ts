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
  drawings: number;
  /** Items and subtopics in the Trash that were under it: a topic with any is not empty. */
  trashed: number;
  due: number;
  /** Notes, cards and questions marked as learned, subtopics included. */
  learned: number;
  children: Topic[];
};

/** Where a restored entry should go. */
export type Destination = "original" | "top" | { topic: number };
export type Restored =
  /** Nothing changed: the place it was in cannot take it. */
  | { outcome: "needs_destination" }
  | { outcome: "item"; id: number; topic_id: number; renamed_key: string | null; challenge_reset: boolean }
  | { outcome: "topic"; id: number; renamed: string | null };

/** One thing in the Trash. `title` is the item's title, front or prompt, or the topic's name. */
export type TrashEntry = {
  id: number;
  at: number;
  kind: "topic" | Content["type"];
  title: string;
  path: string[];
  /** Items and subtopics inside a topic. */
  items: number;
  subtopics: number;
};

export type Choice = { text: string; correct: boolean; explanation?: string };

export type Difficulty = "easy" | "medium" | "hard";

/** A visible test of a challenge, each value as JSON text. */
export type Example = { args: string[]; expected: string };

export type Content =
  | { type: "note"; title: string; body: string; tags: string[] }
  | { type: "card"; front: string; back: string; tags: string[] }
  | { type: "multiple_choice"; prompt: string; options: Choice[]; tags: string[] }
  /** As listed: only the visible tests, and how many others there are. */
  | {
      type: "challenge";
      title: string;
      prompt: string;
      difficulty: Difficulty;
      function: string;
      any_order: boolean;
      examples: Example[];
      hidden: number;
    }
  /** The scene is left out of lists: `drawing` fetches it when the drawing opens. */
  | { type: "drawing"; title: string; tags: string[] }
  /** As listed: `codeItem` brings the file contents. */
  | { type: "code"; title: string; description: string; files: string[]; tags: string[] };

export type Drawing = { id: number; revision: number; title: string; scene: string };

export type CodeFile = { name: string; content: string };
export type CodeContent = { type: "code"; title: string; description: string; files: CodeFile[]; tags: string[] };
/** `own` is true only for code the user made in the app; other code runs after the user says they read it. */
export type CodeItem = { id: number; revision: number; content: CodeContent; own?: boolean };

/** The study items `updateItem` saves, beside code. Notes have their own call. */
export type Editable = Extract<Content, { type: "card" | "multiple_choice" }>;

/** The colors a highlight can have; the empty text is none. */
export const HIGHLIGHT_COLORS = ["yellow", "green", "blue", "pink", "orange", "purple"] as const;
export type HighlightColor = "" | (typeof HIGHLIGHT_COLORS)[number];
/** A learning status of a highlight; the empty text is none. */
export const HIGHLIGHT_STATUSES = ["study", "known"] as const;
export type HighlightStatus = "" | (typeof HIGHLIGHT_STATUSES)[number];
/** What is kept for one highlight, by the id it carries in the text: its note, its status, whether a card was made. */
export type HighlightNote = { id: string; note: string; status: HighlightStatus; card: boolean };
/** A change to one highlight: a field left out stays as it is. */
export type HighlightChange = { id: string; note?: string; status?: HighlightStatus };
/** A card to make from a highlight, by its id. */
export type HighlightCard = { id: string; front: string; back: string };
/** A highlight of a note, with its note's title and topic; `id` is empty while it carries no note or status. */
export type HighlightWord = { item_id: number; topic_id: number; title: string; index: number; id: string; text: string; source: string; cut: boolean; note: string; status: HighlightStatus; card: boolean };
export type WordsCursor = { item_id: number; skip: number };
export type WordsPage = { words: HighlightWord[]; next: WordsCursor | null };
/** One line of a transcript: its start in seconds (null for a line with no time) and its text, which is only ever shown as text. */
export type TranscriptLine = { t: number | null; text: string };
/** The video a note keeps: a YouTube id (11 characters), its title, and the transcript. */
export type VideoNote = { video_id: string; title: string; lang: string; source: "fetched" | "pasted"; transcript: TranscriptLine[] };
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
  /** The ids of the removed items. */
  removed_items: number[];
  removed: number;
  restored: number;
  kept: number;
}

export type PromptLanguage = { preset: "en" | "pt-BR" | "es" } | { other: string };
/** The settings entry that connects an AI agent to the open profile. */
export interface AgentSetup {
  profile: string;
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
export type ImportReport = { added: number; updated: number; unchanged: number; duplicates: number; topic_id: number };
export type ItemKind = "note" | "card" | "multiple_choice" | "challenge" | "drawing" | "code";
/** What an import would do, as `ImportCheck` in `crates/core/src/import_check.rs`. */
export type ImportCheck = {
  levels: { name: string; new: boolean }[];
  topic_id: number | null;
  similar: string[][];
  kinds: { kind: ItemKind; count: number }[];
  added: number;
  replaced: number;
  unchanged: number;
  duplicates: number;
  replacements: { kind: ItemKind; old: string; new: string; edited: boolean }[];
  edited: number;
  lost: { notes: number; statuses: number; cards: number };
  solved_lost: number;
  own_code_notes: number;
  clashes: { key: string; from: ItemKind; to: ItemKind }[];
  /** Every key of another type, listed or not. */
  clash_count: number;
  code_items: number;
  /** For keys of another type: what to tell the AI. */
  fix: string | null;
  seal: string;
};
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
/** A challenge that ships with the app, as the picker lists it. */
export type ExampleChallenge = {
  key: string;
  title: string;
  difficulty: Difficulty;
  tags: string[];
  topic: string;
  /** Some item of the profile already has its key. */
  added: boolean;
};
export type Challenge = ChallengeSummary & {
  revision: number;
  prompt: string;
  function: string;
  starter: Partial<Record<Language, string>>;
  any_order: boolean;
  examples: Example[];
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
  challenges: number;
  code: number;
  drawings: number;
  last_studied: number | null;
};
export type BackupForm = "folder" | "zip";
/** What a backup holds, shown before it is restored. `token` names the checked copy. */
export type BackupPreview = {
  token: string;
  name: string;
  /** In seconds; `null` when unknown. */
  made_at: number | null;
  app: string | null;
  /** `null` when they could not be counted. */
  figures: Figures | null;
  files_missing: boolean;
  broken_references: boolean;
};
export type ProfileStats = { id: string; figures: Figures | null; available: boolean; newer?: boolean };
/** What a video shows before it plays; the picture is a `data:` URL. */
export type VideoPreview = { title: string; thumbnail: string | null; /** Rumble: the id of the video's player. */ embed?: string | null };

export type Failure = { message: string; details: string[] };

/** Data calls for one profile. The backend refuses them once another is open. */
export const apiFor = (profile: string) => ({
  topics: () => invoke<Topic[]>("topics", { profile }),
  createTopic: (parent: number | null, name: string) => invoke<number>("create_topic", { profile, parent, name }),
  renameTopic: (id: number, name: string) => invoke<void>("rename_topic", { profile, id, name }),
  moveTopic: (id: number, parent: number | null) => invoke<void>("move_topic", { profile, id, parent }),
  reorderTopic: (id: number, direction: "up" | "down") => invoke<void>("reorder_topic", { profile, id, direction }),
  mergeTopic: (source: number, target: number) =>
    invoke<MergeReport>("merge_topic", { profile, source, target }),
  deleteTopic: (id: number, destination: number | null) =>
    invoke<MergeReport>("delete_topic", { profile, id, destination }),
  items: (topic: number) => invoke<Item[]>("items", { profile, topic }),
  drill: (topic: number, includeLearned = false) =>
    invoke<Prompt[]>("drill", { profile, topic, includeLearned }),
  drillPool: (topic: number) => invoke<Pool>("drill_pool", { profile, topic }),
  /** Moves an item to the Trash and returns the entry that holds it. */
  trashItem: (id: number) => invoke<number>("trash_item", { profile, id }),
  /** Moves a topic with its subtopics and items to the Trash, and returns the entry. */
  trashTopic: (id: number) => invoke<number>("trash_topic", { profile, id }),
  restoreEntry: (entry: number, destination: Destination) =>
    invoke<Restored>("restore_entry", { profile, entry, destination }),
  listTrash: () => invoke<TrashEntry[]>("list_trash", { profile }),
  /** Deletes these entries for good and returns the ids of their items. */
  purgeEntries: (entries: number[]) => invoke<number[]>("purge_entries", { profile, entries }),
  setLearned: (ids: number[], learned: boolean) => invoke<void>("set_learned", { profile, ids, learned }),
  /** The transcript of a video in a note: the one kept, or else the one YouTube has (asked for only now), which is kept. */
  videoTranscript: (itemId: number, videoId: string, lang: string | null) =>
    invoke<VideoNote>("video_transcript", { profile, itemId, videoId, lang }),
  /** The title and picture of a video, from its site (`youtube`, `vimeo`, `dailymotion` or `rumble`). Only the video id (and an unlisted Vimeo video's hash) is sent. */
  videoPreview: (site: string, videoId: string, hash?: string) => invoke<VideoPreview>("video_preview", { site, videoId, hash: hash ?? null }),
  /** Opens the page of a video whose player cannot be shown (Dailymotion) in the browser. */
  openVideo: (site: string, videoId: string) => invoke<void>("open_video", { site, videoId }),
  /** The notes of the highlights of a note, by the id each highlight carries in the text. */
  highlightNotes: (itemId: number) => invoke<HighlightNote[]>("highlight_notes", { profile, itemId }),
  /** Stores or changes notes and statuses by id, all or none; an empty one takes it off, and one left out stays. */
  setHighlightNotes: (itemId: number, notes: HighlightChange[]) => invoke<void>("set_highlight_notes", { profile, itemId, notes }),
  /** Makes a card from each highlight given, once; those whose card exists are skipped. */
  createHighlightCards: (itemId: number, cards: HighlightCard[]) =>
    invoke<{ added: number; skipped: number }>("create_highlight_cards", { profile, itemId, cards }),
  /** The numbers (in the stored text) of the highlights whose card exists. */
  highlightCardsMade: (itemId: number) => invoke<number[]>("highlight_cards_made", { profile, itemId }),
  /** A page of the highlights that carry a status or a note, across notes. */
  highlightWords: (topic: number | null, after: WordsCursor | null, limit = 500) =>
    invoke<WordsPage>("highlight_words", { profile, topic, after, limit }),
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
  /** What importing the pasted text would do. Nothing is saved. */
  importCheck: (json: string) => invoke<ImportCheck>("import_check", { profile, json }),
  /** Refused unless it still does what the check with this `seal` said. */
  importContent: (json: string, createTopics: boolean, updateExisting: boolean, seal: string) =>
    invoke<ImportReport>("import_content", {
      profile,
      json,
      options: { create_topics: createTopics, update_existing: updateExisting },
      seal,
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
  createItem: (topic: number, item: Editable) => invoke<number>("create_item", { profile, topic, item }),
  codeItem: (id: number) => invoke<CodeItem>("code_item", { profile, id }),
  /**
   * Whether every version of a note came from the app or its examples, so its code runs without the tick. False when
   * `revision`, the one on show, is no longer the stored one. Read only.
   */
  noteOwn: (id: number, revision: number) => invoke<boolean>("note_own", { profile, id, revision }),
  createCode: (topic: number, item: CodeContent) => invoke<number>("create_code", { profile, topic, item }),
  challenges: () => invoke<ChallengeSummary[]>("challenges", { profile }),
  challenge: (id: number) => invoke<Challenge>("challenge", { profile, id }),
  exampleChallenges: () => invoke<ExampleChallenge[]>("example_challenges", { profile }),
  addExampleChallenges: (keys: string[]) => invoke<number>("add_example_challenges", { profile, keys }),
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

/** The folder and file dialogs are the app's: no path ever goes from the window. */
export const backupsApi = {
  /** `null` when the dialog or the backup is cancelled. */
  backUp: (id: string, form: BackupForm, title: string) =>
    invoke<{ path: string; figures: Figures | null } | null>("backup_profile", { id, form, title }),
  cancelBackUp: (id: string) => invoke<void>("backup_cancel", { id }),
  restorePreview: (form: BackupForm, title: string) => invoke<BackupPreview | null>("restore_preview", { form, title }),
  restore: (token: string) => invoke<{ id: string; name: string }>("restore_profile", { token }),
  cancel: () => invoke<void>("restore_cancel"),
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
