# Exam mode

An exam measures what you know with multiple-choice questions and a score. Drilling remains the way to learn.

## Decisions

- Pick one or more topics and a number of questions. Questions are drawn at random, including subtopics.
- Correct answers and explanations appear only at the end.
- A wrong answer is rated Again in the [schedule](scheduling.md). A correct answer leaves the schedule unchanged.
- Planned: an optional time limit; the exam submits when time ends.
- Planned: an optional pass mark, shown as pass or fail.
- Planned: a breakdown by subtopic in the result.
- Planned: past results kept, to show progress per topic.

## Details

- The score is the percentage of correct answers, with equal weight and no penalty for wrong ones.
- Unanswered questions count as wrong in the score, but leave the schedule unchanged.
- Options are shuffled. A question appears at most once per exam.
- If the topics hold fewer questions than requested, say so and use what there is.
- Questions marked as [learned](data-model.md#learned-state) are left out by default. The setup screen shows how many are available and how many learned ones are left out, and the user can include them. If every question is learned, the exam says so instead of starting empty.
- An exam that was started and not submitted is lost when its screen is left: the questions drawn and the answers are held only in the interface. Leaving therefore asks first (`unsaved.exam`, set by `Exam.svelte`): every move to another screen or topic, a profile switch, merging or deleting the open topic or a parent of it, and closing the window or Quit from the app menu. Before Start and after the result nothing is asked. A topic moved, or another topic merged or deleted, while an exam runs leaves the exam open. Planned: continuing an exam later.
- Each attempt stores its settings, the questions as shown (item revisions), the answers and the result, so editing a question later does not change old results.
- The settings are the topics chosen (not their subtopics), the number of questions asked for and whether learned ones were included; the number drawn is kept too, so a score outlives a permanently deleted question. An exam started before these were stored has none. Nothing reads them yet ([data model](data-model.md#exams)).
