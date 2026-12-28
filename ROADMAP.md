# Roadmap

What Atlas Learn does and what is still to come. It is an alpha: plans can change, and there are no dates.

Versions 0.1 and 0.1.1 list all their tasks, checked and open. Version 0.2 and Later list only open ones; other finished tasks are under their area. Tasks under later are not tied to a version: they will arrive over several releases.

A box is checked when the feature is in the `dev` branch. It does not mean it is finished or well tested.

## Version 0.1

- [x] Automatic checks pass on Linux, Windows and macOS
- [ ] First tested downloads for Linux, Windows and macOS
- [x] Help guides for every feature
- [x] Call challenges "Coding challenges" throughout the app and help, so the name is clear
- [x] Delete notes, cards, questions, challenges, drawings and code, with a trash
- [x] Highlighting a selection that includes a math formula works without breaking the formula or the note
- [x] Pick which example challenges to add to your list, instead of adding them all. Each challenge stays an item of its topic, and the page under Study tools only gathers them all
- [x] Import new challenges made by an AI agent from the challenges page, including agents connected directly (MCP)
- [x] A redesigned Import screen that is easier to follow
- [x] Keep the settings of each exam, so a later score history can include it
- [x] Back up a profile and restore it
- [x] License texts shipped with the app, with every bundled font checked
- [x] Settle what cannot easily change later: import format versions, the data format and the app's identifier
- [ ] A security policy, install steps for unsigned builds, checksums and a link to releases
- [x] Create cards and questions by hand
- [x] A warning before leaving an exam in progress
- [x] Highlighting a whole paragraph selected with a double or triple click works, also next to code or formulas
- [ ] Automatic checks of code format, common mistakes and known flaws in dependencies

## Version 0.1.1

- [ ] Reorganise the code folders, with tests in folders of their own, so the project is easier to read
- [ ] Clearer comments across the code

## Version 0.2

- [ ] Drill everything that is due, from all topics, in one session
- [ ] Search all your notes, cards and questions from one place
- [ ] Choose how many new cards and questions you see each day
- [ ] Continue an exam you left halfway
- [ ] After an exam, practice only the questions you got wrong
- [ ] See the cards and questions you keep getting wrong, so you can rewrite or split them
- [ ] Move a single card, question or note to another topic
- [ ] See and restore earlier versions of a note
- [ ] Reset the review progress of an item or a topic
- [ ] Import cards from a spreadsheet (CSV) or a text export from Anki
- [ ] Text size for the whole app, not only the code editors
- [ ] Math graph plotter with sliders, opened from the formulas in notes
- [ ] Search and filter by tag across all topics
- [ ] Ask before upgrading a profile that older versions of the app could no longer open, and say where the backup is
- [ ] A notice when a new version of the app is available, with a link to it
- [ ] See the installed version from the command line

## Later

- [ ] Undo an import made from a file or pasted text
- [ ] Save an exam you build as an item of its topic, with its questions, so you can take that same version again and compare your scores. Each attempt keeps the answer and points of every question, to review later
- [ ] Exam time limit, pass mark, score history and breakdown by subtopic
- [ ] Seeking on Dailymotion and Rumble videos, writing the current video time into a note, highlights on transcript lines, and searching all notes by transcript
- [ ] Match inflected forms of a word, and languages written without spaces besides Chinese, Japanese and Korean
- [ ] Export a topic or the whole library to a file
- [ ] Delete a profile, with a safeguard against doing it by mistake
- [ ] A progress bar and a cancel button when a large profile is copied to another folder
- [ ] Remember which version of the app last saved each profile, and warn before opening data from a newer or older one
- [ ] Run and open code in cards and questions, in drills and exams too
- [ ] Stronger isolation for running code from other people
- [ ] Run Python code
- [ ] History of your solutions to a coding challenge: when you change one, offer to keep it as another version, and track how long each version takes to run, with a chart that compares all versions to see which performs best
- [ ] Challenge creator: design your own coding challenge inside a topic, with its description and tests, and edit it later
- [ ] Several files in the challenge editor, for challenges that need the code split up
- [ ] Load test: run the same script many times and show statistics of its performance, such as the fastest, average, median and slowest run
- [ ] Music theory tools
- [ ] Sheet music editor and player
- [ ] Optional note review with your own OpenRouter key
- [ ] More built-in color themes, picked from the command picker with a live preview as you move through the list, as in VS Code
- [ ] Color themes from an external provider
- [ ] Reorder topics in the sidebar by drag and drop, keeping Move up and Move down for keyboard use
- [ ] Your OpenRouter key in Settings
- [ ] Full keyboard access and clearer feedback for colour-blind users
- [ ] Rebuild menus, dialogs, pickers and other controls on a ready-made accessible component library, so less is custom-made
- [ ] AI agents connected directly (MCP) can read a whole note, so they can make cards and questions from what you wrote
- [ ] Private notes, which AI agents cannot read or search
- [ ] Error log: when something serious goes wrong, the app records it in a log file on your computer and offers you that file to send to support
- [ ] Signed installers
- [ ] Drill or take an exam on a tag, across topics
- [ ] Cards that can be asked in both directions
- [ ] Cards where you type the answer and the app checks it
- [ ] Undo the last answer in a drill
- [ ] Print a note or save it as a PDF
- [ ] Open web links found in notes
- [ ] Import errors in your own language

## Studying

- [x] Notes, quick cards and multiple-choice questions, with formulas
- [x] Drilling with spaced repetition, with an explanation when you get one wrong
- [x] Exam mode with a score and review at the end
- [x] Example studies: basic math, Python, JavaScript, Rust and Lua for beginners, and reading texts in English and Spanish
- [x] Keyboard shortcuts for drilling and editing
- [x] Skip an item during a drill
- [x] Highlights for any subject: highlight terms and phrases in a note, in colors, with notes, and keep them when the text is edited
- [x] Videos in notes: a YouTube, Vimeo, Dailymotion or Rumble link on its own line becomes a video, with a YouTube transcript on demand, and jump to any moment
- [x] Vocabulary from highlights: mark words to learn or known, count them, see all your highlights, and make cards from them
- [x] Highlight marks written inside code in lists and quotes stay plain code

## Organizing and writing

- [x] Topics inside topics: create, rename, move, merge and delete
- [x] Fold topics in the sidebar and put them in your own order
- [x] Markdown note editor with a preview tab and code highlighting
- [x] Notes without a title get a placeholder, an edit and preview tab, and tags shown as labels
- [x] Separate profiles
- [x] Better profile editor
- [x] A Settings screen for theme, language and profiles
- [x] A profile is a folder that can live anywhere, such as another disk, with a choice of which profile opens at start
- [x] Export and import a whole profile as a single zip file
- [x] Edit cards and questions
- [x] Mark notes, cards and questions as learned, to hide them or leave them out of drills and exams
- [x] Drawings with the Excalidraw editor, saved under a topic
- [x] Turn Mermaid text into editable drawings
- [x] List the licenses of everything the app uses in the About page
- [x] Friendlier code editor: Tab indent, auto-closing brackets, suggestions and search
- [x] Save code with several files under a topic
- [x] Import a study shared as a public GitHub repository, as a new profile
- [x] Share a profile's content as a GitHub repository (export)
- [x] Each item in a topic shows an icon for its type
- [x] Filter the items of a topic by text and type
- [x] A copy button next to Edit on each note ("Copy as Markdown"), which leaves out your highlight notes
- [x] Up and down arrows on each topic in the sidebar
- [x] Right-click a topic in the sidebar to open a menu of what you can do with it
- [x] A redesigned form for creating a new topic
- [x] A warning before closing the window with unsaved text

## Code practice

- [x] Lua and JavaScript scratchpad
- [x] Run the code of a saved code item, with files as tabs in a real code editor
- [x] Ready-made Lua and JavaScript examples to start from in the code editor
- [x] Coding challenges that check your answer and time it
- [x] Each challenge in a topic shows its example inputs and expected outputs, without revealing the hidden tests
- [x] Run or open the code blocks of a note from the note itself

## Working with AI

- [x] Import content, with a ready-made prompt for your own AI agent
- [x] Import instructions for one category only, in the language you choose
- [x] Let AI agents add content directly (MCP)
- [x] Undo what an AI agent imported, and switch agent reading and writing off for each profile

## Interface

- [x] About page
- [x] Help section with guides in three languages
- [x] Color themes built in: light, dark, black-and-white (Vercel style), GitHub style and colorful
- [x] English, Brazilian Portuguese and Spanish
- [x] Command picker opened with Cmd+K or Ctrl+K, like in VS Code, to find and run any action
- [x] Privacy text that says exactly what the app sends and to whom

## Releases and project

- [x] Automatic checks on Linux, Windows and macOS
- [x] Manual workflow to build installers
- [x] Choose a license
