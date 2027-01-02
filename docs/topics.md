# Topics

Topics group study content, for example Engineering > Calculus > Differentials.

## Decisions

- Topics form a tree, at most 16 levels deep (`format::MAX_DEPTH`), in imports and in the app.
- A topic has one parent at most. Tags label items, and the filter of a topic matches them among its items. Planned: searching and filtering by tag across all topics.
- Notes, cards and questions can be attached at any level.
- Drilling a topic includes everything under it, with questions and cards from all subtopics mixed together.
- An import that names a missing topic is rejected, listing similar existing paths, unless it explicitly allows creating topics. In the app, the Import screen's check marks a new topic and pressing Import creates it.
- Siblings have a manual order: `topics.position`, ordered `position, name_fold` so topics that share a position fall back to alphabetical. A new, moved, merged-in or imported-and-created topic goes last among its siblings. A database made before the column existed gets it when opened. `Db::reorder_topic(id, Direction)` renumbers the siblings 0..n in the order shown and swaps the topic with its neighbour in one write transaction (the Tauri command `reorder_topic`). In the sidebar a topic has up and down arrows, shown on hover or keyboard focus, and the menu items Move up and Move down. A row under 13.5rem wide (a small window, a deep subtopic) shows only its “…” button: the arrows, add and rename are left to the menu. An arrow at the end of its list is `aria-disabled`, and after a move the focus stays on it. The MCP topic listing follows the same order. Agents cannot reorder.
- Right-clicking a topic's row, its “…” button, or `Shift+F10` or the menu key on it, opens its menu (`ContextMenu.svelte`, filled by the top `TopicTree.svelte`): the topic's screens (Browse, Drill, Exam, Import), Add subtopic, Rename, Collapse or Expand, Move up and down, Move, Merge and Delete. Each runs the same code and confirmations as the sidebar buttons and topic screen. It is drawn in `document.body`, outside the scrolling tree, stays inside the window (`menuPosition.ts`) and closes on Escape, Tab, a press or scroll outside it, a resize or the window losing focus. The rename box keeps the webview's own menu.
- Folding a topic in the sidebar is interface state, not study data: the folded topic ids are kept per profile in the webview's `localStorage` (`atlas-learn.collapsed.<profile>`). Choosing a topic opens the ones above it.

## Changing the tree

| Action | Behavior |
| --- | --- |
| Rename or move a topic | Content and review history go with it |
| Merge two topics | Items and subtopics combine into one, keeping history |
| Delete a topic | An empty topic is removed. Otherwise the topic goes to the [Trash](data-model.md#trash) with its subtopics and items, or you choose a topic that receives its content, which is merged into it |

These actions are available only in the app, not to agents.

As built:

- A topic is empty when it has no items and no subtopics, in the Trash or out of it. Delete never destroys content.
- Merging joins subtopics that share a name. If both topics use a `key`, the moved item gets a numbered suffix and the app lists the change.
- A rename or move that would duplicate a sibling name is refused, suggesting a merge.
- Merge and delete ask for confirmation. Moving to the Trash can be undone at once or from the Trash; a merge, including "move the content to another topic", cannot be undone.

## Paths

In imports, a topic is written as a list of names from the top level down:

```json
"topic": ["Engineering", "Calculus", "Differentials"]
```

A list avoids reserving a separator character, so names may contain `/` or `>`.

Names are unique among siblings, ignoring surrounding spaces and case (Unicode case folding on NFC text, not just ASCII).

## Allowing new topics

Permission to create topics is an option of the import, not part of the content: a `create_topics` argument (default `false`) on the MCP `import_content` tool. In the app the [check before an import](import-format.md#checking-before-importing) marks the levels that would be created, and pressing Import creates them; there is no separate switch.
