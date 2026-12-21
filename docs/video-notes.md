# Video notes

A video note is a [note](editor.md) that also keeps a YouTube video: its id, its title and a transcript. There is no separate kind of note to create: a video is added to a note that already exists and whose text links to it. The note then shows the video player, the transcript as timestamped text that can be filtered and clicked, and the person's own Markdown notes. Only YouTube is supported. Planned: other sites.

## What is stored

A video note is an ordinary item (`kind = 'note'`, with its topic, tags, revisions, learned mark and highlights) plus one row in `note_videos` (`crates/core/src/video_notes.rs`). The row is the person's own copy, like a [highlight note](data-model.md#highlights): it creates no item revision, is not part of the content hash, is never exported, imported or returned by the [MCP server](mcp.md), and is never searched. Adding or removing a video never changes the note's title, text or revision. Deleting the item deletes the row (`ON DELETE CASCADE`), and `undo_batch` keeps a note that has one.

| Column | Holds |
| --- | --- |
| `item_id` | The note (primary key) |
| `video_id` | 11 characters of `A-Z a-z 0-9 _ -` (`CHECK length = 11`); checked again on every read |
| `title` | The video's title, at most 300 characters, no control or invisible characters; may be empty |
| `lang` | The language code of the transcript (`[A-Za-z0-9-]`, at most 35), empty for a pasted one |
| `source` | `fetched` or `pasted` (`CHECK`) |
| `transcript` | JSON `[{"t": seconds or null, "text": "…"}]` |

- A line's `t` is the start in whole seconds, or `null` for a line with no time (shown without a seek button). A time is `m:ss` or `h:mm:ss` with ASCII digits, seconds and minutes under 60, at most `99:59:59` (`parse_time`, `format_time`; the cases are shared with the interface in `crates/core/tests/video_time_cases.json`).
- Limits, counted in characters after NFC: 1,000,000 in all, 20,000 lines, 2,000 in a line. Controls, direction overrides and line or paragraph separators are refused; CRLF becomes LF, a tab becomes a space, a BOM is dropped. `Db::set_video` writes the row in one `BEGIN IMMEDIATE` transaction, only for a note. `Db::video_of` refuses a stored row whose id, language, source or title is not valid, whose transcript is over 8,000,000 bytes or title over 2,000 bytes (counted in bytes before the transcript is read), or whose lines break any rule above, so a profile file made elsewhere cannot reach the interface. `Db::attach_video` gives a note its video in one transaction and refuses a note that already has one; `Db::remove_video` deletes the row. A transcript is never replaced: the app writes one only while the video has none, and a different one comes from removing the video and adding it again.
- `transcript_from_paste` turns a pasted WebVTT or SRT file or YouTube's "Show transcript" copy into `m:ss text` lines before the checks above. A line that starts with a time keeps it; text such as `[Music]` stays text.
- The table is part of schema 3 (not yet released, so changed in place): the app creates it on open when a development database lacks it (`CREATE TABLE IF NOT EXISTS`, safe to run twice). `Db::open_shared` never adds it, and the MCP server never reads it.

## Adding, fetching and removing

The network code is the `atlas-video` crate (`crates/video`); `core` and the MCP server have none. The Tauri commands are in `apps/desktop/src-tauri/src/video.rs`.

- `parse_link` accepts `https://` or no scheme and the hosts `youtube.com`, `www.`, `m.`, `music.`, `youtu.be` and `youtube-nocookie.com`, matched without case, in plain ASCII, with no user name and no port. The forms are `/watch?v=`, `/shorts/`, `/embed/`, `/live/` and `youtu.be/<id>`. The id must be exactly 11 allowed characters, never cut or repaired. `t=`, `list=` and `si=` are ignored; a playlist, channel, search or clip, a repeated `v=`, a look-alike host and any other scheme are refused with their own code.
- `fetch` makes three requests, all to `www.youtube.com` over HTTPS, built from the id or from an address YouTube returned that starts with `https://www.youtube.com/api/timedtext?`: the public oEmbed address (the title), the player endpoint (the list of caption tracks) and the caption file (`srv3` XML). The player endpoint is **not an official, documented API** and can stop working without notice; every failure is one fixed code (`video_offline`, `video_timeout`, `video_insecure`, `video_too_large`, `video_not_found`, `video_rate_limited`, `video_unavailable`, `video_restricted`, `video_no_captions`, `video_malformed`, `video_too_long`) and the interface turns it into one of a few messages (below). The track is chosen in a fixed order: a written track in the wanted language (the interface's), an automatic one in it, then the language of the automatic track (the one spoken), written before automatic, and only then the first written track. A language is matched by its first part (`pt-BR` matches `pt` and `pt-PT`), the exact code first.
- The caption XML is read by hand: a document type or entity declaration is refused, tags are removed, entities are decoded once, control characters are dropped, times are clamped, empty captions are dropped and lines are put in time order. A body is cut at 2,000,000 bytes while it is read, and connecting and each request are limited to 15 and 60 seconds (a fetch makes three, one after another).
- `find_video_links` (a text) returns the ids of at most three different videos it links to (`crates/video/src/find.rs`): bare links and Markdown link targets that pass `parse_link`, never those in code blocks or code spans, with surrounding punctuation taken off. It reads only the text and sends nothing. The interface calls it only for a saved note with no video whose text contains `youtu`.
- `attach_video` (note, link) gives a note that has no video the one of the link, with no title and no transcript. The id is read by `parse_link`; nothing is sent, and the note is not changed.
- `fetch_video` (note) asks for the title and captions of a video that has no transcript; one that has a transcript is left alone and nothing is asked. The result is written only if the note still has that same video, so one removed during the request is not put back. When only the captions fail, the title is kept. If the title cannot be had, nothing is written.
- `set_video_transcript` stores pasted text for a video with no transcript. Text over 4,000,000 bytes is refused before any lock is taken. `remove_video` deletes the video and its transcript, and `video_of` reads it.
- The fetch runs before any database or session lock is taken, so the lock is never held during the network call; one fetch runs at a time (`video_busy`). An ignored test, `cargo test -p atlas-video -- --ignored`, asks the real YouTube and tells whether the captions endpoint still works.

## In a note

- **The offer** (`VideoOffer.svelte`): under the title of a saved note with no video that links to one, in the list and in the editor, "This note links to a YouTube video." with **Add video**, a way to dismiss it (until the app closes) and a choice when there are several links. The line under it says what adding sends. One click attaches the video, so the player's place is there at once, and then asks for the captions.
- **Getting** (`videoFetch.svelte.ts` keeps the running requests, so the list and the editor agree): "Getting the captions…".
- **Failed**, or a video with no transcript: one message, **Try again** with the line about what is sent, and a box to paste the transcript from YouTube's "Show transcript".
- **Ready**: the transcript. A screen reader is told "Transcript ready."
- **Remove video** asks to confirm first, and says the transcript is deleted and the note's text is not changed. In the editor, adding and removing save at once, without the note's Save.

The errors a person sees are few (`errors.ts`): YouTube could not be reached (offline, timeout, insecure connection), the captions could not be had (every other fetch failure), another video is getting its captions, the link is not a YouTube video's, and a pasted text could not be used.

## The player

`VideoPlayer.svelte` shows nothing from YouTube until the person presses **Load player**, a time in the transcript or in the note, or the editor's time button, and accepts a dialog that says the player contacts YouTube and Google and can keep its own cookies. The consent is asked once per profile and session, for every video. Then it makes an iframe whose address is `https://www.youtube-nocookie.com/embed/<id>?enablejsapi=1&origin=<the app's origin>`, with `&start=<whole seconds>` when it does not start at the beginning, built only from an id that matches `^[A-Za-z0-9_-]{11}$` and a number, with `sandbox="allow-scripts allow-same-origin allow-presentation"`, `allow="fullscreen"` and a `referrerpolicy`. No script is loaded from YouTube: seeking and reading the time use the player's `postMessage` protocol written by hand. Every message sent has the target origin `https://www.youtube-nocookie.com`, never `*`; a message received is used only when its origin is that one, its source is the iframe's own window and its time is a finite number of at least 0. The iframe and the listener are removed when the note changes or the page closes.

- A time pressed with no player asks for one and starts it there. Every seek scrolls the player into view.
- The last time of each note's video is kept in memory, per profile, until the app closes (`videoPosition.ts`), and a player loaded again starts there. A frame that the page moves (a note marked learned goes down the list) reloads, and is given the same place; it does not start playing by itself.
- In the list the panel is small: a line instead of the player's box, and the transcript closed under "Transcript". In the editor, from 1100 pixels of window width, the video and transcript are beside the text; below that a loaded player is smaller and stays at the top while the text scrolls.
- The panel shows the address `youtube.com/watch?v=<id>` as text, with a button that copies it.

The transcript (`Transcript.svelte`) is plain text: it is never Markdown, never HTML. It has a filter box (the number of matching lines is shown only while filtering), draws 300 lines at a time (always including the line being said), and is one tab stop with the arrow keys moving between lines. The last line that started at or before the video's time is marked with `aria-current`, a bar and a heavier weight. The list, not the page, scrolls to it, except while the pointer or the focus is in the list; with reduced motion it does not animate. A timed line is a button that seeks the player.

In the note's text, a `[m:ss]` or `[h:mm:ss]` in plain text (not in code, a link or written as `\[`) becomes a seek button when the note has a video. **Insert the current video time** in the editor, or Alt+T ([shortcuts](shortcuts.md)), puts one and a space at the cursor as one undo step; with no player loaded it asks for one instead.

## Security notes

See [Security](security.md#video-notes). The content security policy gains `frame-src https://www.youtube-nocookie.com` (it was `'none'`); nothing else in it, and nothing in `capabilities/`, changed.

## Planned

Other video sites, highlighting transcript lines, searching all notes by transcript, and letting agents read transcripts (a read-only MCP tool).
