# Claude Fable & AIOS: Building the Ultimate Second Brain

> Reference document — methodology behind this repo's `.source_playbook/` structure.
> Router: see `/claude.md`. Cost telemetry for this model is consumed by the
> `ai-monitoring` module (`core_modules/PLAYBOOK_SYSTEM_MONITORING.md`).

## 1. The Engine: Claude Fable

Claude Fable is an advanced AI model released on June 9, 2026, functioning as a public-facing
version of Anthropic's restricted Claude Mythos 5 with additional cyber safeguards. Its
advanced reasoning and ability to handle multi-step knowledge work without constant guidance
make it an ideal engine for an AI Operating System (AIOS).

Resource considerations:

- **Cost:** $10 per million input tokens, $50 per million output tokens (2× Opus pricing).
- **Token burn:** power users report draining a $200/month plan's 5-hour session limit in
  just over an hour. Budget sessions accordingly; the `ai-monitoring` module tracks this
  per workstation.

## 2. The Second Brain Methodology (The Four C's)

Build a functional AIOS by defaulting to doing all work, planning, and communication within
an AI harness (Claude Code, Codex, etc.). The framework:

1. **Context** — static knowledge base housed in local markdown files and folders
   (here: `.source_playbook/Knowledge/`, `core_modules/`).
2. **Connections** — live data integrations via local CLIs or API endpoints
   (e.g., Stripe, Slack, ClickUp — here: Tauri IPC commands and scoped webhooks).
3. **Capabilities** — custom skills and workflows for repeatable tasks
   (here: `.source_playbook/Skills/`).
4. **Cadence** — autonomous automations triggered by schedules or live events
   (here: the `workflow-automation` module's rule engine).

*Pro tip:* use a custom "Grill Me" skill where the AI asks 15–30 targeted questions to
extract your knowledge and save it into the system's memory.

## 3. Context Architecture Engineering

Efficiency depends entirely on how your local files are organized:

- **Routing Tree** — a central file (here: `/claude.md`) that acts as a directory pointing
  the AI to active projects, rules, and wikis.
- **Pulse Check** — if the AI burns excessive tokens or spends 5+ minutes searching for a
  file, reorganize the architecture. (Repo rule: more than 2 searches → fix the router.)
- **Other Worlds** — nest separate projects inside a designated folder (`worlds/`) so the AI
  can `cd` into them while maintaining broad context.
- **Tool Agnosticism** — because the system is just organized files, it's portable. You can
  swap the underlying model without rebuilding.

## 4. Automation & Safety

- **Assembly Line Execution** — chain specialized sub-agents to prevent "context rot." One
  agent researches, clears context, then passes a compact artifact to a drafting agent, and
  so on. Agent contracts live in `.source_playbook/Agents/`.
- **Strict Permission Layers** — never rely on written prompts as a permission layer for
  autonomous cadence. Use scoped API keys to physically restrict what the AI can read, edit,
  or send. A prompt asking nicely is not a firewall; `.source_playbook/Middleware/plan.md` is.
