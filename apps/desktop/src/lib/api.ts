import { getVersion } from "@tauri-apps/api/app";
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
  due: number;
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
  | { type: "drawing"; title: string; tags: string[] };

export type Drawing = { id: number; revision: number; title: string; scene: string };

/** What `updateItem` saves. Notes have their own call. */
export type Editable = Extract<Content, { type: "card" | "multiple_choice" }>;

export type Item = { id: number; revision: number; content: Content };
export type ShownOption = { index: number; text: string };

export type Prompt =
  | { kind: "card"; id: number; front: string; back: string }
  | { kind: "multiple_choice"; id: number; prompt: string; options: ShownOption[] };

export type Feedback = { correct: boolean; correct_index: number; explanation: string | null };
export type Exam = { id: number; requested: number; questions: { prompt: string; options: ShownOption[] }[] };
export type ExamResult = {
  correct: number;
  total: number;
  percent: number;
  review: { prompt: string; options: Choice[]; chosen: number | null; correct: boolean }[];
};
export type ImportReport = { added: number; updated: number; unchanged: number; duplicates: number };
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
export type Profile = { id: string; name: string };
export type ProfileList = { active: string; profiles: Profile[]; warning: string | null };
export type Figures = {
  topics: number;
  notes: number;
  cards: number;
  questions: number;
  last_studied: number | null;
};
export type ProfileStats = { id: string; figures: Figures | null };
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
  drill: (topic: number) => invoke<Prompt[]>("drill", { profile, topic }),
  answerCard: (id: number, remembered: boolean, ms: number) =>
    invoke<void>("answer_card", { profile, id, remembered, ms }),
  answerChoice: (id: number, chosen: number, guessed: boolean, ms: number) =>
    invoke<Feedback>("answer_choice", { profile, id, chosen, guessed, ms }),
  startExam: (topics: number[], count: number) => invoke<Exam>("start_exam", { profile, topics, count }),
  submitExam: (exam: number, answers: (number | null)[]) =>
    invoke<ExamResult>("submit_exam", { profile, exam, answers }),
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
  updateItem: (id: number, revision: number, item: Editable) =>
    invoke<number>("update_item", { profile, id, revision, item }),
  challenges: () => invoke<ChallengeSummary[]>("challenges", { profile }),
  challenge: (id: number) => invoke<Challenge>("challenge", { profile, id }),
  addExampleChallenges: () => invoke<number>("add_example_challenges", { profile }),
  /** Runs the user's code: call only from a Run or Submit button. */
  runChallenge: (id: number, revision: number, language: Language, source: string, submit: boolean) =>
    invoke<ChallengeRun>("run_challenge", { profile, id, revision, language, source, submit }),
  agentPrompt: () => invoke<string>("agent_prompt"),
  challengePrompt: () => invoke<string>("challenge_prompt"),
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
  create: (name: string) => invoke<string>("create_profile", { name }),
  rename: (id: string, name: string) => invoke<void>("rename_profile", { id, name }),
  switch: (id: string) => invoke<void>("switch_profile", { id }),
};

export type DataFolder = {
  folder: string;
  default_folder: string;
  custom: boolean;
  /** `ATLAS_LEARN_DB` decides, so a choice has no effect. */
  env: boolean;
  /** Why a saved folder was not used; `message` is the English refusal behind it. */
  warning: { reason: "unreadable" | "unusable" | "move_failed"; message: string } | null;
};

export type KnownFolder = { id: string; path: string; name: string; current: boolean; available: boolean };

export const dataFolderApi = {
  list: () => invoke<KnownFolder[]>("data_folders"),
  open: (id: string) => invoke<void>("open_data_folder", { id }),
  forget: (id: string) => invoke<void>("forget_data_folder", { id }),
  get: () => invoke<DataFolder>("data_folder"),
  /** The system folder dialog. `null` when it is cancelled. */
  pick: (title: string) => invoke<string | null>("pick_data_folder", { title }),
  check: (folder: string) => invoke<{ has_data: boolean }>("check_data_folder", { folder }),
  set: (folder: string, moveData: boolean) => invoke<void>("set_data_folder", { folder, moveData }),
  useDefault: () => invoke<void>("use_default_data_folder"),
  restart: () => invoke<void>("restart_app"),
};

/** The version the app was built with. */
export const appVersion = () => getVersion();

export const appApi = {
  openLink: (link: LinkName) => invoke<void>("open_link", { link }),
};

export const failure = (e: unknown): Failure =>
  typeof e === "object" && e !== null && "message" in e
    ? { details: [], ...(e as { message: string; details?: string[] }), message: messageOf(e as { message: string }) }
    : { message: String(e), details: [] };
