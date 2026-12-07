import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import type { LinkName } from "./links";

export type Topic = {
  id: number;
  name: string;
  notes: number;
  cards: number;
  questions: number;
  due: number;
  children: Topic[];
};

export type Choice = { text: string; correct: boolean; explanation?: string };

export type Content =
  | { type: "note"; title: string; body: string; tags: string[] }
  | { type: "card"; front: string; back: string; tags: string[] }
  | { type: "multiple_choice"; prompt: string; options: Choice[]; tags: string[] };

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
export type Profile = { id: string; name: string };
export type ProfileList = { active: string; profiles: Profile[]; warning: string | null };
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
  updateItem: (id: number, revision: number, item: Editable) =>
    invoke<number>("update_item", { profile, id, revision, item }),
  agentPrompt: () => invoke<string>("agent_prompt"),
});

export type Api = ReturnType<typeof apiFor>;

// Scripts touch no profile data, so these are not bound to one.
export const runnerApi = {
  run: (language: "lua" | "javascript", source: string) =>
    invoke<Outcome>("run_script", { language, source }),
  stop: () => invoke<void>("stop_script"),
};

export const profilesApi = {
  list: () => invoke<ProfileList>("profiles"),
  create: (name: string) => invoke<string>("create_profile", { name }),
  rename: (id: string, name: string) => invoke<void>("rename_profile", { id, name }),
  switch: (id: string) => invoke<void>("switch_profile", { id }),
};

/** The version the app was built with. */
export const appVersion = () => getVersion();

export const appApi = {
  openLink: (link: LinkName) => invoke<void>("open_link", { link }),
};

export const failure = (e: unknown): Failure =>
  typeof e === "object" && e !== null && "message" in e
    ? { details: [], ...(e as { message: string; details?: string[] }) }
    : { message: String(e), details: [] };
