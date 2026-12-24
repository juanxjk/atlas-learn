# Connect an AI agent (MCP)

Agents that support MCP can work with Atlas Learn directly. They read and search your topics and add notes, cards, multiple-choice questions and coding challenges, without any copying and pasting. Atlas Learn itself never calls an AI.

## Connect one

1. Open **Settings** and choose the **AI agents** tab.
2. Choose **Copy** and add the entry to your agent's MCP settings. If your agent uses another format or asks for a command, use the same `command`, `args` and, if shown, `env` values. In a command, quote a path that has spaces.
3. To let the agent add material, turn on **Allow agents to add and update content in this profile**. It is off in a new profile.
4. Ask your agent to prepare material. It appears in Atlas Learn as it is added.

The entry connects the agent to the profile that was open when you copied it. If you move or update the app, copy it again.

## Stay in control

- Under **What agents may do in this profile**, turn off reading, writing or both. The change applies from the agent's next request.
- Every new profile starts with writing off, the first one too. Profiles you already had keep their setting.
- The app calls no AI, but an agent may send what it reads from your topics to its own AI service.
- A challenge an agent adds contains code. Nothing runs when it is added: before you run it, read the code and tick that you did.
- Agents cannot delete anything. An agent that imports an item again with the same key can replace it, even one you added yourself.
- Under **Recent agent imports**, choose **Undo** to take an import back. Items it added are removed and items it replaced go back to how they were. Anything you reviewed, used in an exam, marked as learned, moved, put in the Trash or changed since stays, as does a challenge you submitted a solution to, and you are told how many. A solution you typed but did not submit is lost with a challenge that is removed.
