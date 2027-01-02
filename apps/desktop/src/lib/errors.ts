// Errors arrive with a `code`; the interface writes them in its own language. The English `message`
// from the core is shown for a code that is not listed here (for example `rejected`).
import { t } from "./i18n.svelte";
import type { Key } from "./i18n/en";

/** Codes sent by `Error::code` in `crates/core/src/lib.rs`, and by the app itself, that have a text. */
export const TRANSLATED: Record<string, Key> = {
  invalid_format: "error.invalid_format",
  missing_topic: "error.missing_topic",
  existing_keys: "error.existing_keys",
  prompt_option: "error.prompt_option",
  changed_since_check: "error.changed_since_check",
  in_trash: "error.in_trash",
  newer_format: "error.newer_format",
  not_json: "error.not_json",
  not_json_chat: "error.not_json_chat",
  file: "error.file",
  database: "error.database",
  unreadable_data: "error.unreadable_data",
  scheduling: "error.scheduling",
  open_data: "error.open_data",
  browser: "error.browser",
  script_busy: "error.script_busy",
  runner_failed: "error.runner_failed",
  link_empty: "error.link_empty",
  link_not_github: "error.link_not_github",
  link_owner: "error.link_owner",
  link_repo: "error.link_repo",
  link_ref: "error.link_ref",
  link_extra: "error.link_extra",
  download_offline: "error.download_offline",
  download_timeout: "error.download_timeout",
  download_insecure: "error.download_insecure",
  download_too_large: "error.download_too_large",
  download_not_found: "error.download_not_found",
  download_rate_limited: "error.download_rate_limited",
  download_unavailable: "error.download_unavailable",
  archive_not_zip: "error.archive_not_zip",
  archive_too_many_entries: "error.archive_too_many_entries",
  archive_unsafe_entry: "error.archive_unsafe_entry",
  archive_encrypted: "error.archive_encrypted",
  archive_unsupported: "error.archive_unsupported",
  archive_collision: "error.archive_collision",
  archive_more_than_one_root: "error.archive_more_than_one_root",
  archive_no_manifest: "error.archive_no_manifest",
  archive_manifest: "error.archive_manifest",
  archive_unknown_field: "error.archive_unknown_field",
  archive_newer_version: "error.archive_newer_version",
  archive_empty: "error.archive_empty",
  archive_too_many_files: "error.archive_too_many_files",
  archive_file_too_big: "error.archive_file_too_big",
  archive_too_big: "error.archive_too_big",
  archive_not_text: "error.archive_not_text",
  preview_gone: "error.preview_gone",
  export_empty: "error.export_empty",
  export_too_many_files: "error.export_too_many_files",
  export_too_big: "error.export_too_big",
  export_exists: "error.export_exists",
  export_folder: "error.export_folder",
  video_link_empty: "error.video_link",
  video_link_too_long: "error.video_link",
  video_link_not_https: "error.video_link",
  video_link_not_youtube: "error.video_link",
  video_link_playlist: "error.video_link",
  video_link_not_a_video: "error.video_link",
  video_link_bad_id: "error.video_link",
  video_link_ambiguous: "error.video_link",
  video_offline: "error.video_offline",
  video_timeout: "error.video_offline",
  video_insecure: "error.video_offline",
  video_too_large: "error.video_captions",
  video_not_found: "error.video_captions",
  video_rate_limited: "error.video_captions",
  video_unavailable: "error.video_captions",
  video_restricted: "error.video_captions",
  video_no_captions: "error.video_captions",
  video_malformed: "error.video_captions",
  video_too_long: "error.video_captions",
  video_busy: "error.video_busy",
};

/** The reasons the core gives for a refused action. They are English sentences, so they are matched by shape. */
const REJECTED: [RegExp, Key][] = [
  [/^this item is not a challenge$/, "rejected.notChallenge"],
  [/^this challenge no longer exists$/, "rejected.challengeGone"],
  [/^this challenge changed since you opened it; copy your code and open it again$/, "rejected.challengeChanged"],
  [/^more keys were sent than there are example challenges$/, "rejected.examplesCount"],
  [/^one of the chosen challenges is not an example of this app$/, "rejected.examplesUnknown"],
  [/^there are no questions to ask$/, "rejected.noQuestions"],
  [/^no such exam$/, "rejected.noExam"],
  [/^this exam was already submitted$/, "rejected.examSubmitted"],
  [/^one answer slot is needed per question$/, "rejected.answerSlots"],
  [/^exam holds a non-question$/, "rejected.examNotQuestion"],
  [/^no such option$/, "rejected.noOption"],
  [/^only cards and questions are drilled$/, "rejected.drillKinds"],
  [/^this item is not a card$/, "rejected.notCard"],
  [/^this item is not a question$/, "rejected.notQuestion"],
  [/^another profile is open now, so nothing was changed$/, "rejected.profileOtherOpen"],
  [/^no profile is open, so nothing was changed$/, "rejected.noProfileOpen"],
  [/^this profile is open, so it cannot be removed from the list$/, "rejected.forgetOpen"],
  [/^the last profile cannot be removed from the list$/, "rejected.forgetLast"],
  [/^this profile is open in another copy of the app$/, "rejected.profileBusy"],
  [/^that profile already uses that folder$/, "rejected.sameFolder"],
  [/^that folder already holds a profile$/, "rejected.folderHoldsProfile"],
  [/^that folder is already used by another profile$/, "rejected.folderUsed"],
  [/^that folder does not hold a profile$/, "rejected.folderNoProfile"],
  [/^that folder does not hold a readable profile$/, "rejected.folderUnreadable"],
  [/^this profile was written by a newer version of the app$/, "rejected.profileNewer"],
  [
    /^this profile was made by a development version from before the first release, so it cannot be opened; its files were left as they are$/,
    "rejected.profileDevelopment",
  ],
  [/^this profile has folders nested too deeply to copy$/, "rejected.copyDepth"],
  [/^this profile has too many files to copy$/, "rejected.copyCount"],
  [/^the copy of the database did not pass its integrity check$/, "rejected.copyIntegrity"],
  [/^the file of this profile is missing$/, "rejected.profileFileMissing"],
  [/^the profile's folder belongs to another profile$/, "rejected.profileForeign"],
  [/^the list of profiles was written by a newer version of the app$/, "rejected.profileListNewer"],
  [/^this profile does not exist$/, "rejected.profileMissing"],
  [/^a profile named "(?<name>.*)" already exists$/s, "rejected.profileExists"],
  [/^the database path must name a file$/, "rejected.profilePath"],
  [/^no data folder on this system$/, "rejected.noDataFolder"],
  [/^the folder path is not valid text$/, "rejected.folderText"],
  [/^the folder path must be 1 to \d+ characters$/, "rejected.folderLength"],
  [/^the folder path has control characters$/, "rejected.folderControl"],
  [/^the folder path must be absolute$/, "rejected.folderRelative"],
  [/^the folder path must not contain "\.\."$/, "rejected.folderParent"],
  [/^the folder is on a network share, which is not safe for a database$/, "rejected.folderNetwork"],
  [/^the folder does not exist$/, "rejected.folderMissing"],
  [/^that is not a folder$/, "rejected.folderNotDir"],
  [/^the folder is inside the program's own folder$/, "rejected.folderInProgram"],
  [/^the folder is not writable$/, "rejected.folderNotWritable"],
  [/^that folder holds the data of a development version$/, "rejected.folderDevelopment"],
  [/^that folder holds the data of the released app$/, "rejected.folderReleased"],
  [/^(?<name>.+) is not a readable Atlas Learn database$/, "rejected.dbUnreadable"],
  [/^(?<name>.+) was written by a newer version of the app$/, "rejected.dbNewer"],
  [/^that folder already holds Atlas Learn data, so nothing was moved$/, "rejected.folderHasData"],
  [/^this drawing no longer exists$/, "rejected.drawingGone"],
  [/^this item is not a drawing$/, "rejected.notDrawing"],
  [/^this file has a reserved field name$/, "rejected.reservedField"],
  [/^only cards, questions and code can be saved here$/, "rejected.saveKinds"],
  [/^only cards and questions can be created here$/, "rejected.createKinds"],
  [/^only code can be created here$/, "rejected.createCode"],
  [/^this item is not a note$/, "rejected.notNote"],
  [/^this item is not a code item$/, "rejected.notCode"],
  [/^all the questions are marked as learned$/, "rejected.allLearned"],
  [/^that import cannot be undone$/, "rejected.undoImport"],
  [/^at most (?<max>\d+) items can be changed at once$/, "rejected.itemsPerCall"],
  [/^item \d+ does not exist or cannot be marked as learned$/, "rejected.notLearnable"],
  [/^a key belongs to an item of another type$/, "rejected.keyKind"],
  [/^key "(?<key>.*)" belongs to a \w+ and cannot become a \w+$/s, "rejected.keyKindNamed"],
  [/^the profile changed while it was open, so nothing was imported; try again$/, "rejected.importProfileChanged"],
  [/^an item to be merged is damaged$/, "rejected.mergeDamaged"],
  [/^that folder holds a copy of a profile that is already listed$/, "rejected.folderProfileListed"],
  [/^that site is not supported$/, "rejected.videoSite"],
  [/^that video cannot be opened$/, "rejected.videoOpen"],
  [/^that profile is not the one open$/, "rejected.profileNotOpen"],
  [/^the path of this program is not valid text$/, "rejected.programPath"],
  [/^the (?:transcript|preview|export|work) did not finish$/, "rejected.unfinished"],
  [/^this (?:card|question|note|script|drawing|code item) no longer exists$/, "rejected.itemGone"],
  [/^this drawing changed since you opened it; close it and open it again$/, "rejected.drawingChanged"],
  [
    /^this (?:card|question|note|script|code item) changed since you opened it; copy your text and open it again$/,
    "rejected.itemChanged",
  ],
  [/^a topic cannot move into itself$/, "rejected.topicIntoItself"],
  [/^a topic cannot be merged into itself or its own subtopics$/, "rejected.mergeIntoItself"],
  [/^choose where this topic's content should go$/, "rejected.chooseDestination"],
  [/^topics can be (?<depth>\d+) levels deep at most$/, "rejected.topicDepth"],
  [/^a topic named "(?<name>.*)" is already there; merge them instead$/s, "rejected.topicExists"],
  [/^this topic no longer exists$/, "rejected.topicGone"],
  [
    /^the database of that profile is not laid out as Atlas Learn writes it, so it was not opened$/,
    "rejected.unexpectedSchema",
  ],
  [/^the files folder of this profile is not a plain folder$/, "rejected.filesNotFolder"],
  [/^a file of this profile changed while it was being copied$/, "rejected.fileChanged"],
  [/^this item no longer exists$/, "rejected.itemGone"],
  [/^this is no longer in the Trash$/, "rejected.trashGone"],
  [/^this entry of the Trash is damaged$/, "rejected.trashDamaged"],
  [/^this profile cannot take any more items$/, "rejected.noMoreItems"],
  [/^a question of this exam was deleted permanently; start a new exam$/, "rejected.examPurged"],
  [/^this study was made by a newer version of Atlas Learn$/, "error.archive_newer_version"],
  [/^the database has schema version (?<version>\S+), which this app cannot open$/, "rejected.schemaVersion"],
  [/^at most (?<max>\d+) highlight notes can be changed at once$/, "rejected.highlightNotesPerCall"],
  [/^item \d+ does not exist or is not a note$/, "rejected.notANote"],
  [/^a highlight id must have 4 to 16 lowercase letters or digits$/, "rejected.highlightId"],
  [/^a highlight note must be on one line$/, "rejected.highlightNoteOneLine"],
  [/^a highlight note cannot contain control or invisible characters$/, "rejected.highlightNoteChars"],
  [/^a highlight note has at most (?<max>\d+) characters$/, "rejected.highlightNoteLength"],
  [/^a note can keep at most (?<max>\d+) highlight notes$/, "rejected.highlightNotesPerNote"],
  [/^unknown learning status$/, "rejected.highlightStatus"],
  [/^at most (?<max>\d+) cards can be made at once$/, "rejected.highlightCards"],
  [/^that highlight is not in this note$/, "rejected.highlightGone"],
  [/^the key of that card is taken by another item$/, "rejected.highlightCardKey"],
  [/^the stored video of this note is not valid$/, "rejected.videoStored"],
  [/^this note has no video$/, "rejected.videoNone"],
  [/^a transcript cannot contain control characters$/, "error.video_captions"],
  [/^a transcript has at most (?<max>\d+) lines$/, "error.video_captions"],
  [/^a transcript line has at most (?<max>\d+) characters$/, "error.video_captions"],
  [/^a transcript time is too large$/, "error.video_captions"],
  [/^a transcript has at most (?<max>\d+) characters$/, "error.video_captions"],
  [/^a video title cannot contain control or invisible characters$/, "rejected.videoStored"],
  [/^a video title has at most (?<max>\d+) characters$/, "rejected.videoStored"],
  [/^that is not a YouTube video id$/, "rejected.videoStored"],
  [/^that is not a language code$/, "rejected.videoStored"],
  [/^unknown transcript source$/, "rejected.videoStored"],
  [/^a caption has a time that cannot be read$/, "error.video_captions"],
  [/^that highlight is in this note more than once; edit the note and save it again$/, "rejected.highlightRepeated"],
  [/^this profile is too large to back up$/, "rejected.backupTooLarge"],
  [
    /^the backup was cancelled, but an unfinished copy could not be removed from the folder you chose$/,
    "rejected.backupNotRemoved",
  ],
  [/^a file of this profile has a name that other systems cannot use$/, "rejected.backupFileName"],
  [
    /^the database of this profile holds something Atlas Learn did not write, so no backup was made$/,
    "rejected.backupSchema",
  ],
  [/^the database of this profile is damaged, so no backup was made$/, "rejected.backupSourceDamaged"],
  [/^a backup cannot be kept inside the folder of a profile$/, "rejected.backupInsideProfile"],
  [/^the folder path is too long$/, "rejected.backupPathLong"],
  [/^there are too many backups with this name there$/, "rejected.backupNames"],
  [
    /^the copy of the database did not pass its check, so no backup was made: (?<reason>.*)$/,
    "rejected.backupCopyCheck",
  ],
  [/^the database of this backup is damaged$/, "rejected.restoreDamaged"],
  [/^this backup was made by a newer version of the app; update the app$/, "rejected.restoreNewer"],
  [/^that folder is not a backup$/, "rejected.restoreNotBackup"],
  [/^the restore was cancelled$/, "rejected.restoreCancelled"],
  [/^a file of this backup is not a plain file$/, "rejected.restoreNotPlain"],
  [
    /^this copy has an unfinished change; if you still have the original, open it in Atlas Learn, close it and copy it again; if this is your only copy, Help, "Profiles and your data", says how to recover it$/,
    "rejected.restoreUnfinished",
  ],
  [/^this backup has no database$/, "rejected.restoreNoDatabase"],
  [/^the copy changed while it was being read; try again$/, "rejected.restoreChanged"],
  [/^choose the backup again$/, "rejected.restoreAgain"],
  [/^that is a profile in use; use Back up on it$/, "rejected.restoreLive"],
  [/^that profile is open in another copy of the app$/, "rejected.restoreLocked"],
  [/^choose the folder "(?<folder>.*)" inside that one$/, "rejected.restoreInside"],
  [/^there are too many profiles with this name$/, "rejected.restoreNames"],
  [/^that folder is a backup; use Restore a backup$/, "rejected.folderIsBackup"],
  [/^the zip file could not be written$/, "rejected.zipWrite"],
  [/^the zip file did not pass its check$/, "rejected.zipCheck"],
  [/^that file is not a readable zip$/, "rejected.zipUnreadable"],
  [/^this backup is too large to restore$/, "rejected.zipTooLarge"],
  [/^that zip has an unsafe entry: (?<name>.*)$/, "rejected.zipUnsafe"],
  [/^that zip has an encrypted entry$/, "rejected.zipEncrypted"],
  [/^that zip uses a compression that is not supported$/, "rejected.zipCompression"],
  [/^that zip has two entries with the same name$/, "rejected.zipSameName"],
  [/^that zip has more than one folder$/, "rejected.zipRoots"],
];

type Raw = { message: string; details?: string[]; code?: unknown; params?: unknown };

/** The message in the active language, or the English one if the code is unknown. */
export function messageOf(raw: Raw): string {
  if (raw.code === "rejected") {
    for (const [pattern, key] of REJECTED) {
      const found = pattern.exec(raw.message);
      if (found) return t(key, { ...found.groups });
    }
    return raw.message;
  }
  const key = typeof raw.code === "string" ? Object.hasOwn(TRANSLATED, raw.code) && TRANSLATED[raw.code] : false;
  if (!key) return raw.message;
  const params: Record<string, string> = {};
  if (typeof raw.params === "object" && raw.params !== null) {
    for (const [name, value] of Object.entries(raw.params)) if (typeof value === "string") params[name] = value;
  }
  // Why the data could not be opened is a refusal of the core, with a text of its own.
  if (raw.code === "open_data" && params.reason)
    params.reason = messageOf({ message: params.reason, code: "rejected" });
  return t(key, params);
}

const DEVELOPMENT_FILES =
  "Files made by a development version from before the first release were left where they are and not imported.";

/** The start-up warning of the profile list: one line for each thing that went wrong. */
export function warningText(raw: string): string {
  return raw
    .split("\n")
    .map((line) => {
      const open = /^Could not open the profile "(?<name>.*)": (?<reason>.*)$/s.exec(line);
      if (open?.groups) {
        return t("profile.warnOpen", {
          name: open.groups.name,
          reason: messageOf({ message: open.groups.reason, code: "rejected" }),
        });
      }
      return line === DEVELOPMENT_FILES ? t("profile.warnDevelopmentFiles") : line;
    })
    .join(" ");
}
