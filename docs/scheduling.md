# Scheduling

Spaced repetition schedules the next review, so weak items come back sooner. The algorithm is [FSRS](https://github.com/open-spaced-repetition).

- A session serves the cards and questions that are due.
- Notes are reference material and are not scheduled.
- New items are capped per day, so a large import does not flood the queue.

## Learned items

An item marked [learned](data-model.md#learned-state) keeps its schedule untouched. A drill leaves learned cards and questions out by default, and they do not use the daily allowance of new items. The user can choose "Include learned items" when starting, and the screen shows how many would be added. Cards can also be marked, or unmarked, during a drill. A topic's due count leaves learned items out.

## Skipping during a drill

A drill can skip an item (the **Skip** button or the `S` key). A skip only moves the item to the end of the session's queue in the interface: it records no review, changes no schedule and does not use the daily allowance of new items. The item is reviewed when it comes back; if the session ends first, it stays due as before. Skip is off when the item is the last one left, since skipping it would change nothing.

## Multiple-choice questions

- Options are shuffled on every review.
- A wrong answer is rated Again, and shows why the chosen option is wrong and which one is correct.
- A correct answer is rated Good, or Hard if the user presses "I guessed".

## Quick cards

The user rates their own recall. They rate a card Again or Good.
