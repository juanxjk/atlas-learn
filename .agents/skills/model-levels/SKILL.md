---
name: model-levels
description: Pick the model for a level (top, high, standard, light) in the agent you are running. Use before starting another agent for a review or a draft, or when a rule or skill names a model level.
---

# Model levels

Rules and skills name a level, not a model. This is the only file with model names.

| Level | Used for | Claude Code | Codex | Any other agent |
| --- | --- | --- | --- | --- |
| Top | Only when the user asks | `fable` | `gpt-6.3-astra` | A premium tier above its usual strongest, if it has one |
| High | Independent reviews | `opus` | `gpt-6.2-sol` | Its strongest reasoning model, not counting a premium tier |
| Standard | Implementing | `sonnet` | `gpt-6.1-terra` | Its balanced, faster model |
| Light | Drafts that are then checked | `haiku` | `gpt-6-luna` | Its cheapest capable model |

The levels pair models by what each vendor recommends them for, not by measured ability. Names were checked on 2026-12-23 ([Claude Code](https://code.claude.com/docs/en/model-config), [Codex](https://learn.chatgpt.com/docs/models)). If one is gone, use that vendor's equivalent and update the table. An agent that offers several vendors' models uses the column of the family in use.

## Independent review

- A fresh agent that did not do the work, never yourself and never one that inherits your conversation.
- High level, high effort. Plan edge cases use extra high effort (`xhigh`).
- Claude Code: start a new agent with the Agent tool, not a fork or a resumed one, and set `model` and `effort`.
- Codex: set the model and the reasoning effort in the spawn request or the agent file.
- If your agent cannot start another one, ask the user to run the review in a separate session.
