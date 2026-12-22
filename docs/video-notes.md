# Video notes

A YouTube link alone on a line of a [note](editor.md) is shown as a video: the player, and under it one **Transcript** button. A note can have several. There is no separate kind of note and nothing to add: the link in the text is the video. YouTube, Vimeo, Dailymotion and Rumble are supported; see [Sites](#sites).

## Sites

`videoSites.ts` holds everything that differs: which links are a video (`videoOf`: `https:` only, fixed hosts written exactly (no port, not even a default one, and no look-alike dot that the URL parser would fold into the real host), no user name, exact ids), the player's address, and what is said to the player.

| Site | Links read | Player | Time buttons | Preview | Transcript |
| --- | --- | --- | --- | --- | --- |
| YouTube | `watch?v=`, `youtu.be`, `shorts`, `live`, `embed` | `youtube-nocookie.com/embed/<id>` | yes (`postMessage`) | yes | yes |
| Vimeo | `vimeo.com/<id>`, `vimeo.com/<id>/<hash>` (unlisted), `player.vimeo.com/video/<id>?h=<hash>` | `player.vimeo.com/video/<id>?app_id=122963[&h=<hash>]` | yes (player.js `postMessage`) | yes | no |
| Dailymotion | `dailymotion.com/video/<id>`, `/embed/video/<id>`, `dai.ly/<id>` | none: a card with the preview and an **Open on Dailymotion** button (`open_video`) | no | yes | no |
| Rumble | `rumble.com/embed/<id>/`, and a video's page `rumble.com/v<id>-<name>.html` (its id is not the player's) | `rumble.com/embed/<player id>/` | no | yes | no |

A Rumble page link needs Rumble to say the player's id: `video_preview` does it (`https://rumble.com/api/Media/oembed.json?url=https://rumble.com/<page id>`, the `html` of the answer names `https://rumble.com/embed/<id>/`), by itself with the preview, or when the person presses the video while previews are off; no player is built from the page's id. Dailymotion has no player here: its embed without a Player ID of the page's own is refused (HTTP 403), and a shipped ID would belong to someone else, so the block is a card (title and picture, as the preview) with a button that opens `https://www.dailymotion.com/video/<id>`, built in Rust from the checked id, in the system browser (`open_video`). Planned: playing inside the note with the person's own Dailymotion Player ID. Rumble only plays: their player messages are not documented for an iframe without their script, and no script is loaded, so a time written in a note skips them (it moves the nearest video above that can be moved). Planned: a paste fallback for a transcript (`transcript_from_paste` in core exists, with no caller yet) and seeking on them once it can be checked in a real window. Vimeo has no public captions without an account, so there is no transcript.

## What is stored

Only transcripts are stored, one row per note and video in `video_transcripts` (`crates/core/src/video_notes.rs`). The row is the person's own copy, like a [highlight note](data-model.md#highlights): it creates no item revision, is not part of the content fingerprint, is never exported, imported or returned by the [MCP server](mcp.md), and is never searched. The link itself is ordinary note text. Deleting the item deletes its rows (`ON DELETE CASCADE`), and `undo_batch` keeps a note that has one.

| Column | Holds |
| --- | --- |
| `item_id`, `video_id` | The note and the video (together the primary key); `video_id` is 11 characters of `A-Z a-z 0-9 _ -` (`CHECK length = 11`), checked again on every read |
| `title` | The video's title, at most 300 characters, no control or invisible characters; may be empty |
| `lang` | The language code of the transcript (`[A-Za-z0-9-]`, at most 35) |
| `source` | `fetched` or `pasted` (`CHECK`) |
| `transcript` | JSON `[{"t": seconds or null, "text": "…"}]` |

- A line's `t` is the start in whole seconds, or `null` for a line with no time (shown without a seek button). A time is `m:ss` or `h:mm:ss` with ASCII digits, seconds and minutes under 60, at most `99:59:59` (`parse_time`, `format_time`; the cases are shared with the interface in `crates/core/tests/video_time_cases.json`).
- Limits, counted in characters after NFC: 1,000,000 in all, 20,000 lines, 2,000 in a line. Controls, direction overrides and line or paragraph separators are refused; CRLF becomes LF, a tab becomes a space, a BOM is dropped. `Db::set_video` writes the row (replacing the one of that note and video) in one `BEGIN IMMEDIATE` transaction, only for a note. `Db::video_of(item, video_id)` refuses a stored row whose id, language, source or title is not valid, whose transcript is over 8,000,000 bytes or title over 2,000 bytes (counted in bytes before the transcript is read), or whose lines break any rule above, so a profile file made elsewhere cannot reach the interface.
- The table is part of schema 3 (not yet released, so changed in place): the app creates it on open when a development database lacks it (`CREATE TABLE IF NOT EXISTS`, safe to run twice) and drops `note_videos`, the one-video-per-note table of earlier development builds. `Db::open_shared` never adds it, and the MCP server never reads it.

## Recognizing and fetching

The network code is the `atlas-video` crate (`crates/video`); `core` and the MCP server have none. The Tauri commands are in `apps/desktop/src-tauri/src/video.rs`.

- `parse_link` accepts `https://` or no scheme and the hosts `youtube.com`, `www.`, `m.`, `music.`, `youtu.be` and `youtube-nocookie.com`, matched without case, in plain ASCII, with no user name and no port. The forms are `/watch?v=`, `/shorts/`, `/embed/`, `/live/` and `youtu.be/<id>`. The id must be exactly 11 allowed characters, never cut or repaired. `t=`, `list=` and `si=` are ignored; a playlist, channel, search or clip, a repeated `v=`, a look-alike host and any other scheme are refused with their own code.
- `fetch` makes three requests, all to `www.youtube.com` over HTTPS, built from the id or from an address YouTube returned that starts with `https://www.youtube.com/api/timedtext?`: the public oEmbed address (the title), the player endpoint (the list of caption tracks) and the caption file (`srv3` XML). The player endpoint is **not an official, documented API** and can stop working without notice; every failure is one fixed code (`video_offline`, `video_timeout`, `video_insecure`, `video_too_large`, `video_not_found`, `video_rate_limited`, `video_unavailable`, `video_restricted`, `video_no_captions`, `video_malformed`, `video_too_long`) and the interface turns it into one of a few messages (below). The track is chosen in a fixed order: a written track in the wanted language (the interface's), an automatic one in it, then the language of the automatic track (the one spoken), written before automatic, and only then the first written track. A language is matched by its first part (`pt-BR` matches `pt` and `pt-PT`), the exact code first.
- The caption XML is read by hand: a document type or entity declaration is refused, tags are removed, entities are decoded once, control characters are dropped, times are clamped, empty captions are dropped and lines are put in time order. A body is cut at 2,000,000 bytes while it is read, and connecting and each request are limited to 15 and 60 seconds (a fetch makes three, one after another).
- `video_transcript` (note, video id, language) returns the transcript kept for that note and video, or else fetches it, keeps it and returns it. Nothing is asked when one is kept, and a video with no captions keeps nothing (the person sees one line saying there is no transcript, and the next press tries again). The id is checked again before anything is asked. When only the captions fail, the title is not kept either.
- The fetch runs before any database or session lock is taken, so the lock is never held during the network call; one fetch runs at a time (`video_busy`). An ignored test, `cargo test -p atlas-video -- --ignored`, asks the real YouTube and tells whether the captions endpoint still works.

## In a note

`videoSites.ts` (`videoOf`) decides what is a video, with the same rules as `parse_link` for YouTube (`https:` only; `parse_link` itself has no caller in the app and is kept as the reference the interface follows). `markdown.ts` marks a line that holds only such a link as `div.md-video[data-video]` with the link as its text (the `videoBlock` extension; also the whole of a list item). A link inside a sentence, in code or in a Markdown link stays text, and a page that does not ask for videos shows the link as text. `Markdown.svelte` with `videos` mounts a `VideoBlock.svelte` in each such place after the text is sanitized; `NoteHighlights.svelte` asks for it, so a saved note, a note being previewed in the editor and a note in the list all show videos.

- A block is the player and, in a saved note, one **Transcript** button. Nothing is fetched until it is pressed; then "Getting the captions…" shows, and the transcript (or one line saying none could be had) replaces it. Closing and opening it again asks for nothing.
- A highlight made in the note never covers a video: the block is opaque to the source map (`sourceMap.ts`) and to the sentence finder.
- Players are made again when the note's text changes; each starts where it was (below).

A failed fetch shows a quiet note under the bar, never an alarm or a form. When the video has no transcript to get (no captions, unavailable, restricted, unreadable) the note says so and the button stays off for that player; when it may work later (offline, timeout, rate limit, another fetch running) the note says why and the button stays on, so the next press tries again. The messages are in `errors.ts`.

## The preview

A block shows the video's title and picture before it plays. `video_preview` (site, video id, hash) asks the site for them (`crates/video/src/preview.rs`): the oEmbed address for the title and the picture. YouTube's picture is `https://i.ytimg.com/vi/<id>/mqdefault.jpg`, built from the checked id; for Vimeo and Dailymotion the oEmbed answer names the picture, and its address is used only on that site's picture host (`i.vimeocdn.com`, `*.dmcdn.net`, `*.rumble.cloud`), with plain characters and at most a plain query. The transport allows exactly these addresses (`http::allowed`) and follows no redirect. Rumble asks about the page id and takes the picture from `*.rumble.cloud`. The picture is kept only if it is a JPEG of at most 200,000 bytes, and reaches the page as a `data:image/jpeg;base64` URL, so the page loads nothing from the web; the policy gains `img-src 'self' data:`. Nothing is stored: the interface keeps each answer in memory for the session (`videoPreviews.svelte.ts`), asks about a video once, and at most three at a time. A failure is silent and the block is shown plainly.

This is the one request made without a click. It is on by default and turned off in Settings, Privacy (`atlas-learn.videoPreviews` in the webview's storage, like the theme); off, nothing is asked until the person presses a button.

## The player

`VideoPlayer.svelte` shows nothing from YouTube until the person presses **Load player**, a time in the transcript or in the note, (there is no dialog: the player connects to YouTube and Google and can keep its own cookies, which Settings, Privacy says in words). Then it makes an iframe whose address is `https://www.youtube-nocookie.com/embed/<id>?enablejsapi=1&origin=<the app's origin>`, with `&start=<whole seconds>` when it does not start at the beginning, built only from an id that matches `^[A-Za-z0-9_-]{11}$` and a number, with `sandbox="allow-scripts allow-same-origin allow-presentation"`, `allow="fullscreen"` and a `referrerpolicy`. No script is loaded from YouTube: seeking and reading the time use the player's `postMessage` protocol written by hand. Every message sent has the target origin `https://www.youtube-nocookie.com`, never `*`; a message received is used only when its origin is that one, its source is the iframe's own window and its time is a finite number of at least 0. The iframe and the listener are removed when the note changes or the page closes.

- A time pressed with no player asks for one and starts it there. Every seek scrolls the player into view.
- The last time of each video (by note and video id) is kept in memory, per profile, until the app closes (`videoPosition.ts`), and a player loaded again starts there. A frame that the page moves (a note marked learned goes down the list) reloads, and is given the same place; it does not start playing by itself.

The transcript (`Transcript.svelte`) is plain text: it is never Markdown, never HTML. It has a filter box (the number of matching lines is shown only while filtering), draws 300 lines at a time (always including the line being said; rows off screen are skipped by the browser with `content-visibility: auto`), and is one tab stop with the arrow keys moving between lines. The last line that started at or before the video's time is marked with `aria-current`, a bar and a heavier weight. The list, not the page, scrolls to it, except while the pointer or the focus is in the list; with reduced motion it does not animate. A timed line is a button that seeks the player.

In the note's text, a `[m:ss]` or `[h:mm:ss]` in plain text (not in code, a link or written as `\[`) becomes a seek button when the note has a video; it moves the nearest video above it, or the first one when none is above. Planned: a way to write the current time into the note.

## Security notes

See [Security](security.md#video-notes). The content security policy gains `frame-src https://www.youtube-nocookie.com https://player.vimeo.com https://rumble.com` (it was `'none'`) and `img-src 'self' data:`; nothing else in it, and nothing in `capabilities/`, changed. A player's page cannot call the app's commands (Tauri refuses a remote origin); no `remote` capability may be added for these hosts.

## Planned

Other video sites, writing the current video time into the note, highlighting transcript lines, searching all notes by transcript, and letting agents read transcripts (a read-only MCP tool).
