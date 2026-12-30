# Legacy feature migration tracker

## Goal

Move the complete JARVIS capability set into the active `brain/` architecture. The migration is complete only when the Rust GUI and the standalone brain use the new implementation, the compatibility loader is no longer needed, and the behavior and safety checks from the legacy suite have coverage in the new suite.

This tracker records source and behavior. Moving files or adding import wrappers does not count as feature migration.

## Current architecture

- `brain/native_gui_bridge.py` starts `app.assistant.JARVIS` after `brain.legacy_bootstrap.install()`. The Rust GUI therefore still depends on the legacy assistant and module aliases.
- `brain/main.py` is a separate small NDJSON brain with a 14-tool allowlist. It does not expose the full legacy feature set.
- Many top-level packages already exist, but several import Settings, tool types, or implementations from `brain.legacy`.
- The legacy suite under `brain/legacy/tests` is the behavior reference. Existing tests are not evidence that the new runtime is independent of legacy code.

## Feature inventory

| Capability | Legacy source / behavior reference | New destination | Migration status |
| --- | --- | --- | --- |
| Settings, providers, secrets, aliases, memory and conversation state | `legacy/config`, `legacy/app/secure_store.py`, `legacy/app/ui/store.py`, `legacy/memory`; configuration, storage and lifecycle tests | `brain/config`, `brain/jarvis`, `brain/memory`, `brain/storage` | Partial; Settings and legacy storage remain dependencies |
| Chat, prompts, language detection, model providers and streaming | `legacy/app/assistant.py`, `legacy/app/llm_client.py`, `legacy/app/llm_providers.py`, `legacy/language`; text, provider, language and streaming tests | `brain/app`, `brain/language`, `brain/jarvis` | Not migrated; GUI adapter instantiates legacy JARVIS |
| Tool registry, planning, approvals, audit and execution policy | `legacy/tools`; tool-system, validation, lifecycle, approval and intent-repair tests | `brain/tools`, `brain/jarvis` | Partial; new planner has a reduced allowlist; native approvals still use legacy pipeline |
| Computer control, apps/windows, keyboard/mouse, clipboard, files and screen/vision | `legacy/computer_control`, `legacy/app/vision.py`; computer, file, screen, vision, approval and safety tests | `brain/computer_control`, `brain/vision` | Partial; native adapters call legacy implementations |
| Speech input, languages, wake word, continuous listening, TTS and interruption | `legacy/speech`, `legacy/voice`, `legacy/app/voice_assistant.py`; voice, wake, multilingual and cancellation tests | `brain/speech`, `brain/voice` | Partial; modules exist, native bridge still imports flat legacy packages |
| Weather, news, web search and local calendar | `legacy/weather`, `legacy/news`, `legacy/websearch`, `legacy/localcalendar`; service and tool tests | Existing `brain/weather`, `brain/news`, `brain/websearch`, `brain/localcalendar` | Partial; implementations exist but still depend on legacy Settings/tool primitives |
| MCP tools and external server lifecycle | `legacy/mcp_host`, `legacy/config/mcp_servers.json`; MCP and tool-system tests | `brain/mcp_host` | Partial; new toolset imports legacy registry/error types |
| Agents, documents, files, memory, delegation, scheduling and app discovery | `legacy/agents`; agent and workflow tests | `brain/agents` | Not migrated; current package re-exports legacy classes |
| Development tools: Code Studio, workflows, validation, sandbox, edits, reports and history | `legacy/development`, `legacy/tasks`; code, workflow, validation and history tests | `brain/development`, `brain/tasks` | Partial; packages exist but still import legacy Settings and helpers; new GUI Code Studio is not complete |
| Saarthi project orchestration, monitoring, submissions and recovery | `legacy/app/saarthi`; Saarthi lifecycle, concurrency, diagnostics, monitoring, progress and recovery tests | `brain/saarthi` | Not migrated; native GUI adapter still imports legacy Saarthi |
| Desktop UI, HUD, activity, settings, audio device controls and connection lifecycle | `legacy/app/ui`, `legacy/app/main.py`, `legacy/app/wt_bridge`; UI, HUD and lifecycle tests | Rust/Slint GUI plus new protocol services | Partial; see `docs/LEGACY_TO_NEW_FEATURE_MAP.md`. Chat, voice, HUD, Agents, Tools, Tasks, Memory, attachments, image analysis, approvals and message queue are wired. Code Studio, terminal/git, pinned chats and export/import remain gaps. Backend modules still depend on legacy code. |

## Migration sequence

1. Establish new canonical configuration, persistence, tool contracts, permission policy and audit APIs. Keep temporary shims that preserve object identity while callers move.
2. Port the assistant and model/provider layer to new packages. Make the standalone NDJSON brain use the same planner and tool runtime as the GUI.
3. Port the computer-control and file/screen capabilities behind the new tool contracts; preserve allowlists, approval tokens, audit records and cancellation.
4. Port speech, wake, language and voice services; retain single microphone ownership and stop/interruption behavior.
5. Port information services, MCP, agents, development workflows and Saarthi onto the new contracts.
6. Switch the Rust GUI bridge to the new application service. Remove compatibility bootstrap, flat imports and `brain/legacy` only after no production or test code depends on them.
7. Run the migrated Python suite and Windows UI acceptance gates. Remove or rewrite legacy tests only after equivalent behavior tests pass.

## Completion gates

- No production module imports `brain.legacy`, flat legacy package names, or `brain.legacy_bootstrap`.
- `brain/main.py` and the Rust GUI bridge use one application service, policy engine, settings store and tool registry.
- Every legacy capability above has an explicit new implementation and a behavior test, including failure, cancellation, approval and persistence paths.
- Existing safety boundaries remain enforced by the new runtime; tests prove rejected or unapproved actions do not execute.
- Windows build and runtime checks are recorded before the new GUI replaces the Python fallback.
