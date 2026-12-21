# Video notes

A video note is a [note](editor.md) that also keeps a YouTube video: its id, its title and a transcript. The person pastes a link, and the note shows the video player, the transcript as timestamped text that can be filtered and clicked, and the person's own Markdown notes beside it. Only YouTube is supported. Planned: other sites.

## What is stored

A video note is an ordinary item (`kind = 'note'`, with its topic, tags, revisions, learned mark and highlights) plus one row in `note_videos` (`crates/core/src/video_notes.rs`). The row is the person's own copy, like a [highlight note](data-model.md#highlights): it creates no item revision, is not part of the content hash, is never exported, imported or returned by the [MCP server](mcp.md), and is never searched. The one exception is the title: a title fetched when the note is added also becomes the note's own, ordinary title. Deleting the item deletes the row (`ON DELETE CASCADE`), and `undo_batch` keeps a note that has one.

| Column | Holds |
| --- | --- |
| `item_id` | The note (primary key) |
| `video_id` | 11 characters of `A-Z a-z 0-9 _ -` (`CHECK length = 11`); checked again on every read |
| `title` | The video's title, at most 300 characters, no control or invisible characters; may be empty |
| `lang` | The language code of the transcript (`[A-Za-z0-9-]`, at most 35), empty for a pasted one |
| `source` | `fetched` or `pasted` (`CHECK`) |
| `transcript` | JSON `[{"t": seconds or null, "text": "…"}]` |

- A line's `t` is the start in whole seconds, or `null` for a line with no time (shown without a seek button). A time is `m:ss` or `h:mm:ss` with ASCII digits, seconds and minutes under 60, at most `99:59:59` (`parse_time`, `format_time`; the cases are shared with the interface in `crates/core/tests/video_time_cases.json`).
- Limits, counted in characters after NFC: 1,000,000 in all, 20,000 lines, 2,000 in a line. Controls, direction overrides and line or paragraph separators are refused; CRLF becomes LF, a tab becomes a space, a BOM is dropped. `Db::set_video` replaces the row in one `BEGIN IMMEDIATE` transaction, only for a note. `Db::video_of` refuses a stored row whose id, language, source or title is not valid, whose transcript is over 8,000,000 bytes or title over 2,000 bytes (counted in bytes before the transcript is read), or whose lines break any rule above, so a profile file made elsewhere cannot reach the interface. `Db::create_video_note` adds the note and its video in one transaction.
- `transcript_from_paste` turns a pasted WebVTT or SRT file or YouTube's "Show transcript" copy into `m:ss text` lines before the checks above. A line that starts with a time keeps it; text such as `[Music]` stays text.
- The table is part of schema 3 (not yet released, so changed in place): the app creates it on open when a development database lacks it (`CREATE TABLE IF NOT EXISTS`, safe to run twice). `Db::open_shared` never adds it, and the MCP server never reads it.

## Adding and fetching

The network code is the `atlas-video` crate (`crates/video`); `core` and the MCP server have none. The Tauri commands are in `apps/desktop/src-tauri/src/video.rs`.

- `parse_link` accepts `https://` or no scheme and the hosts `youtube.com`, `www.`, `m.`, `music.`, `youtu.be` and `youtube-nocookie.com`, matched without case, in plain ASCII, with no user name and no port. The forms are `/watch?v=`, `/shorts/`, `/embed/`, `/live/` and `youtu.be/<id>`. The id must be exactly 11 allowed characters, never cut or repaired. `t=`, `list=` and `si=` are ignored; a playlist, channel, search or clip, a repeated `v=`, a look-alike host and any other scheme are refused with their own code.
- `fetch` makes three requests, all to `www.youtube.com` over HTTPS, built from the id or from an address YouTube returned that starts with `https://www.youtube.com/api/timedtext?`: the public oEmbed address (the title), the player endpoint (the list of caption tracks) and the caption file (`srv3` XML). The player endpoint is **not an official, documented API** and can stop working without notice; every failure is one fixed code (`video_offline`, `video_timeout`, `video_insecure`, `video_too_large`, `video_not_found`, `video_rate_limited`, `video_unavailable`, `video_restricted`, `video_no_captions`, `video_malformed`, `video_too_long`) and the interface offers to paste the transcript instead. The track is chosen in a fixed order: a written track in the wanted language, an automatic one in it, the first written track, the first automatic one.
- The caption XML is read by hand: a document type or entity declaration is refused, tags are removed, entities are decoded once, control characters are dropped, times are clamped, empty captions are dropped and lines are put in time order. A body is cut at 2,000,000 bytes while it is read, and connecting and each request are limited to 15 and 60 seconds (a fetch makes three, one after another).
- `add_video_note` (link, `fetch`, title and body for a note that is not fetched), `fetch_video` (replaces the transcript of an existing video note) and `set_video_transcript` (pasted text) are the commands that change it; `video_of` reads it. The fetch runs before any database or session lock is taken, so the lock is never held during the network call; one fetch runs at a time (`video_busy`); a failure writes nothing. An ignored test, `cargo test -p atlas-video -- --ignored`, asks the real YouTube and tells whether the captions endpoint still works.

## The player

`VideoPlayer.svelte` shows nothing from YouTube until the person presses **Load player** and accepts a dialog that says the player contacts YouTube and Google. The consent is kept per profile, note and session. Then it makes an iframe whose address is `https://www.youtube-nocookie.com/embed/<id>?enablejsapi=1&origin=<the app's origin>`, built only from an id that matches `^[A-Za-z0-9_-]{11}$`, with `sandbox="allow-scripts allow-same-origin allow-presentation"`, `allow="fullscreen"` and a `referrerpolicy`. No script is loaded from YouTube: seeking and reading the time use the player's `postMessage` protocol written by hand. Every message sent has the target origin `https://www.youtube-nocookie.com`, never `*`; a message received is used only when its origin is that one, its source is the iframe's own window and its time is a finite number of at least 0. The iframe and the listener are removed when the note changes or the page closes.

The transcript (`Transcript.svelte`) is plain text: it is never Markdown, never HTML. It has a filter box, draws 300 lines at a time, is one tab stop with the arrow keys moving between lines, and marks the line nearest the current time with `aria-current`. A timed line is a button that seeks the player. In the note's text, a `[m:ss]` or `[h:mm:ss]` in plain text (not in code, a link or written as `\[`) becomes a seek button while the page has a player; **Insert the video's time** in the editor puts one at the cursor as one undo step.

## Security notes

See [Security](security.md#video-notes). The content security policy gains `frame-src https://www.youtube-nocookie.com` (it was `'none'`); nothing else in it, and nothing in `capabilities/`, changed.

## Planned

Other video sites, highlighting transcript lines, searching all notes by transcript, and letting agents read transcripts (a read-only MCP tool).
