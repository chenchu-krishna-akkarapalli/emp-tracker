You have access to the following sources:
- @.source_playbook (root playbook directory)
- @.source_playbook/core_modules (individual module playbooks)

## Task 1: Build the `claude.md` Routing Tree

Create a `claude.md` file that acts as the central router for the AI agent. It must include these sections, in this order:

1. **Role, Mission & Persona** — Define the AI's goal, primary objective, and operating persona (e.g., an executive assistant focused on minimizing time spent on operations and admin).
2. **Knowledge Base Mapping** — Provide exact file paths for static data: the wiki path, the "hot cache," and the "master index."
3. **Navigation Instructions** — Don't just list paths. Tell the agent *how* to search and traverse the knowledge base effectively.
4. **Skills & Sub-Agents** — Map where custom skills and sub-agents live, describe how they're structured, list which are currently active, and specify *when* each should be triggered.
5. **Tools & API Keys** — Detail available external tools and point to the specific API keys the agent is allowed to use.
6. **Rules & References** — Point to static reference documents and rule files.
7. **"Other Worlds" Connections** — Point to a folder containing separate nested projects (e.g., a book project, a website codebase, a YouTube OS) so the agent can `cd` into them without requiring a separate workspace.

## Task 2: Update Core Module Playbooks

Using the routing tree structure above, update each file in `@.source_playbook/core_modules` to follow a consistent format:

- **Module Name** — Clear title matching the routing tree reference.
- **Purpose** — One-line description of what the module handles.
- **File Paths** — Exact paths to all files the module depends on.
- **Triggers** — When and how the agent should invoke this module.
- **Dependencies** — Other modules or tools this module requires.
- **Rules & Constraints** — Guardrails specific to this module.

## Task 3: Create `claude-fable-second-brain.md`

Create a separate reference document covering the Claude Fable AIOS methodology. Use the content below as the basis:

---

# Claude Fable & AIOS: Building the Ultimate Second Brain

## 1. The Engine: Claude Fable
Claude Fable is an advanced AI model released on June 9, 2026, functioning as a public-facing version of Anthropic's restricted Claude Mythos 5 with additional cyber safeguards. Its advanced reasoning and ability to handle multi-step knowledge work without constant guidance make it an ideal engine for an AI Operating System (AIOS).

Resource considerations:
- **Cost:** $10 per million input tokens, $50 per million output tokens (2x Opus pricing).
- **Token Burn:** Power users report draining a $200/month plan's 5-hour session limit in just over an hour.

## 2. The Second Brain Methodology (The Four C's)
Build a functional AIOS by defaulting to doing all work, planning, and communication within an AI harness (Claude Code, Codex, etc.). The framework:

1. **Context** — Static knowledge base housed in local markdown files and folders.
2. **Connections** — Live data integrations via local CLIs or API endpoints (e.g., Stripe, Slack, ClickUp).
3. **Capabilities** — Custom skills and workflows for repeatable tasks.
4. **Cadence** — Autonomous automations triggered by schedules or live events.

*Pro Tip:* Use a custom "Grill Me" skill where the AI asks 15–30 targeted questions to extract your knowledge and save it into the system's memory.

## 3. Context Architecture Engineering
Efficiency depends entirely on how your local files are organized:

- **Routing Tree** — A central file (e.g., `claude.md`) that acts as a directory pointing the AI to active projects, rules, and wikis.
- **Pulse Check** — If the AI burns excessive tokens or spends 5+ minutes searching for a file, reorganize the architecture.
- **Other Worlds** — Nest separate projects inside a designated folder so the AI can `cd` into them while maintaining broad context.
- **Tool Agnosticism** — Because the system is just organized files, it's portable. You can swap the underlying model without rebuilding.

## 4. Automation & Safety
- **Assembly Line Execution** — Chain specialized sub-agents to prevent "context rot." One agent researches, clears context, then passes data to a drafting agent, and so on.
- **Strict Permission Layers** — Never rely on written prompts as a permission layer for autonomous cadence. Use scoped API keys to physically restrict what the AI can read, edit, or send.