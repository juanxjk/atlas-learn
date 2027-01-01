# Write and run code

## Where to write code

- The **Scratchpad**, under **Study tools** in the sidebar, is a free page to try a script. What you write there is kept until you close the app. To keep it, press **Save to topic** and choose the **Topic**, the **Title** and the **File name**. If you changed it and close the app, it asks first.
- **New code** in a topic keeps code with your notes. One code item can hold up to 20 files.

## Run it

1. Choose Lua or JavaScript in **Language**. A new code item starts as `main.lua`; in a code item the file name decides, `.lua` for Lua and `.js` for JavaScript.
2. Press **Run**, or press Cmd or Ctrl + Enter inside the editor. Press **Stop** to end a script early.
3. What the script prints appears under **Output**, as plain text.

- Only the file you have open runs, with the text you see, saved or not. The other files are not loaded.
- A script runs on your computer with no access to your files or the network, and stops after 5 seconds. This is not a full sandbox: only run code you understand.
- Nothing runs by itself. Code runs only when you press **Run**.

## Code that came from somewhere else

- Code you did not write in the app, such as an imported study or an example, shows a red note above the editor.
- To run it, read it and tick **I have read this code and want to run it**. Until then **Run** stays off.
- The tick lasts until you close the app, and it is asked again when the code changes.

## Code from a note

- Press **Open in editor** under a code block of a note to bring its code here. Lua and JavaScript open in the **Scratchpad**, in their language. If the Scratchpad holds text you changed, you are asked first and can press **Replace**, and Undo brings your text back.
- Code in other languages opens as a new code item in the topic, with one file. It is saved only when you press **Save**, and only Lua and JavaScript files run.
- Opening code never runs it. A note that came from somewhere else asks you to read its code and tick the box first, as above.

## Start from an example

- Press **Examples** above the editor to see short programs for the language you are using, from the basics to coroutines, classes and generators. Each one prints what it does when you press **Run**.
- Pick one to fill the editor. If you changed the text, you are asked first and can press **Replace**, and Undo brings your text back. Nothing runs until you press **Run**.
- In a code item the list follows the open file, so a `.lua` file shows Lua examples and a `.js` file shows JavaScript ones.

## Work with files

- Press **Add file** for another file. Double-click a tab, or press `F2`, to rename it. Use the cross next to a tab, or press `Delete` on it, to close it. You are asked first, and nothing is final until you save.
- **Hide details** folds the title, description and tags to leave more room for the code, and **Show details** brings them back.
- A file that mixes kinds of line breaks opens read-only and is saved unchanged.
- Under the editor you see the language, the line and column, the size and a **Wrap lines** switch. Press Cmd or Ctrl with + or - inside the editor to change the size of the text, or with 0 to reset it. With several files, `Ctrl+PageUp` and `Ctrl+PageDown` switch between them.
- Press Cmd or Ctrl + F inside the editor to search, and Tab to indent. To leave the editor with the keyboard, press Esc then Tab.
- As you type, the editor closes brackets and quotes and suggests words.
