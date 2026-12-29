# Profiles and your data

A profile is a separate place for your study material. Use one for each person or purpose, such as work and school.

Profiles have no password: anyone using your computer account can open them.

## Work with profiles

- Open **Manage profiles** from the profile switcher to see all of them.
- Each card shows how much the profile holds, when you last studied it and its folder. A profile marked as not available has lost its folder or file. Connect the drive again, or remove it from the list.
- A folder synced by Dropbox, iCloud or similar can damage a profile while it is open. Switch to another profile before it syncs.
- Choose **New profile**, type a name and choose **Create**. A new profile starts empty and opens right away. To keep its files somewhere else, first use **Choose where to keep it…**.
- Choose **Open a profile folder…** to add a profile you already have in a folder. Pick the folder, check it and choose **Add profile**. Open only folders you made or trust: code in them can run without asking.
- Use the pencil on a profile to **Rename** it. **Remove from list** takes it off the list, and its folder and files stay where they are. The open profile cannot be removed.
- Choose **Switch** to open another profile.
- Press the star on a profile (**Set as default**) to open it every time the app starts.
- A profile saved by a newer version of the app says so on its card. Update the app to open it. Nothing in it is changed.
- A profile or backup made by a development version from before the first release cannot be opened. Its files are left as they are.

## Your data

- Everything is saved on your computer, in a folder for each profile. The app needs no account. If you keep a profile in a folder that another program syncs online, that program copies it.

## Back up and restore

- In **Manage profiles**, choose **Back up…** on a profile, pick **One zip file** or **A folder**, then choose where to save it. Copying a profile's folder by hand while the app is open can miss recent changes, so use **Back up…**.
- To stop a backup that is running, choose **Cancel** beside it. Nothing is saved.
- A backup is not encrypted: anyone who can open it can read it. A folder that syncs online uploads it.
- Choose **Restore a backup…**, then the zip file or folder. Look at what it holds and choose **Restore**. It becomes a new profile, and your other profiles are not changed.
- Restore only backups you made or trust: code in them can run without asking.
- AI agents cannot use a restored profile until you allow them. An agent set up for the original still uses the original.

## A copy with an unfinished change

A folder or zip copied while a change was being written cannot be opened or restored. If you still have the original, open it in the app, close the app and copy it again.

If this is your only copy, and it is your own, you can undo the unfinished change yourself. Whatever was being saved at that moment is lost:

1. If it is a zip, unzip it.
2. Make a second copy of the whole folder and keep it aside. Do not delete or move any file in it, the one ending in `-journal` included.
3. Install the free SQLite command-line tool, `sqlite3`, if your computer does not have it.
4. In a terminal, go into the folder that holds `profile.db` and `profile.db-journal`, and run `sqlite3 profile.db "PRAGMA integrity_check;"`. It undoes the change and should answer `ok`, and the file ending in `-journal` is then gone.
5. Open the folder or restore it again. If `sqlite3` answered anything else, keep your second copy.

## When the app goes online

The app goes online only in the cases below. The site it contacts sees your network address and what was asked for. The app never sends your notes.

- Video titles and pictures: when a note with a video is on screen, the app asks the site of the video (YouTube, Vimeo, Dailymotion or Rumble). This happens on its own, without a click. It is on by default. To stop it, turn off **Show video titles and pictures** in **Settings**, under **Privacy**.
- Playing a video: the player of YouTube, Vimeo or Rumble connects to that site, and for YouTube to Google. The player may also contact other services of its own.
- **Transcript**: under a YouTube video, the app asks YouTube for the text.
- **Download and check**: when you import a study, the app downloads it from GitHub.
- Opening your browser: a Dailymotion video, and the pages of the project and its author on GitHub.

The app calls no AI. An AI agent that you connect, or a chat that you paste into, can send what it reads or what you paste to its own service.

## Where deleted things are

- What you delete stays in the profile's **Trash** until you choose **Delete permanently** or **Empty Trash**. Nothing is emptied on its own.
- Permanent deletion does not reach copies made before it: backups you made, copies in the profile's folder, folders you copied, exports, or copies another program made. They can still hold the text.
