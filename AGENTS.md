# AGENTS.md: guide for AI agents and contributors

**AIS.ChatCraft** is a native desktop client for [AIS.chat](https://app.ais-chat.schule) and other chat
backends (OpenAI-compatible servers, Claude via API, the Claude subscription through the local Claude
CLI). Rust only, egui/eframe, **no Electron, no Tauri**. HTML (learning apps, connector views) runs
only **sandboxed**: in the separate `aiscraft-preview` process (wry, optional via the app's
`preview` feature) or, where the owner decided it (e.g. connector views as a side panel), in a
webview embedded in the main window with the same lockdown as the preview: its own origin per
launch (custom scheme, never `file://`), a Content-Security-Policy without network except the
domains a connector declares, incognito (nothing stored), no navigation away, no new windows or
downloads, every permission refused, no WebRTC, and no channel to the app but the JSON-RPC bridge
whose calls go through the normal approval rules. The egui UI itself never becomes HTML. It follows the conventions of the
storytold Craft apps (see `~/code/photocraft/AGENTS.md`): never crash, every action is a command,
tests are the gate. Product name in user-facing text: **AIS.ChatCraft** (AIS and AIS.chat are
different things; never shorten to "AIS"). Machine names stay `aiscraft-*`. User-facing text is
German.

Repo: `FWU-DE/aiscraft` (public since 2026-11-23; never commit code from the `ais-schule` org or secrets). Backlog: GitHub issues. AutoCraft (storytold/autocraft) is set up
to triage and implement issues; see `deploy/autocraft/`.

## 1. Workspace map (layers: a crate may only depend on lower ones)

```text
crates/
  core       L0  data model, errors, memory rules (serde only, no I/O)
  rsc        L0  Next.js wire protocol: React Flight parser, server action ids, page payloads
  store      L1  SQLite (FTS5 search, artifacts, settings, usage); schema migrations in Store::init
  backends   L1  AIS.chat (session cookie + server action), OpenAI-compatible, Anthropic, Claude CLI,
                 Google Vertex AI (service account JWT, models found by trying them), browser login
                 (DevTools), AG-UI agents (#277, run endpoint + SSE events, frontend tools), SSE helpers
  mcp        L1  MCP client (stdio, Streamable HTTP) for connectors
  board      L1  whiteboard: yrs CRDT model + egui widget + mind map layout
  voice      L1  recording, playback, transcription, text to speech (OpenAI, AIS.chat)
  desktop    L1  computer use (#97): programs on this computer through the accessibility APIs
                 (Windows UI Automation via `uiautomation`, Apache-2.0; macOS/Linux „noch nicht
                 verfügbar“), the hard block list (`policy.rs`), key chords, a fake for tests
  collab     L1  plug-in: live collaboration on yrs artifacts (y-sync over WebSocket, join codes);
                 engine feature `collab`, see crates/collab/README.md
  engine     L2  state, command registry, chat/tool loop, artifacts, schedules, connectors, usage
  ui         L3  egui shell (thin: renders state, dispatches commands)
apps/
  aiscraft      desktop app (+ `--control` JSON control channel, token-protected)
  aiscraft-cli  CLI (chat, login, status, search, export, `call`, `mcp` server)
  aiscraft-collab-server  relay for live collaboration (rooms on disk, compaction, /healthz)
  aiscraft-preview  HTML preview of one learning app (wry webview, own process, CSP, no network,
                    no navigation), connector views (MCP Apps, `--bridge`: JSON-RPC over
                    stdin/stdout, network only to declared domains) and H5P content in the
                    optional H5P player (`--h5p`, own `aiscraft-h5p` protocol, #62; the player is
                    a GPL download built by packaging/h5p-player, never in the app package);
                    needs WebKitGTK 4.1 on Linux
deploy/autocraft  Coolify compose for AutoCraft
deploy/collab     Dockerfile and Coolify compose for the collab relay
.github/workflows/nod-runtime.yml  keeps the pinned n8n Nod Windows runtime of the optional own computer
                  (#94) current: weekly, signature checked, opens a pull request
docs/craft-libs.md  which shared Craft libraries we use, defer or reject, and why
```

### Shared Craft libraries

Where a crate of [storytold/craft-libs](https://github.com/storytold/craft-libs) does the job, use
it instead of writing our own; check `docs/craft-libs.md` before adding plumbing. In use:
`craft-atomic` (every file write: exports, secrets, tokens, attachments), `craft-jsonrpc` +
`craft-mcp` (`aiscraft-cli mcp`), `craft-math` (LaTeX formulas in `ui/src/math.rs`), `craft-control-protocol` (`aiscraft --control`, requests are
`{"token", "id", "method", "params"}`). All entries in `[workspace.dependencies]` share one pin
(full rev until craft-libs tags a release); update them together and commit `Cargo.lock`.
The egui crates come from the storytold egui fork through `[patch.crates-io]`, like craft-libs
itself; keep that block in step with craft-libs' root `Cargo.toml` when bumping the pin.

## 2. Golden rules

1. **Never crash.** No `unwrap`/`expect`/`panic!`/indexing that can panic in non-test code (workspace
   lints deny them), no `unsafe`. Input from servers, files, models and users is hostile: cap sizes,
   use `get()`, return `Err` with a German message a person can act on.
2. **Everything is a command.** New behaviour = a command in `crates/engine/src/commands.rs` (id,
   label, group, params doc, run). The UI, CLI, control channel and MCP server all dispatch by id.
3. **Every command has a functional test.** `every_command_has_a_functional_test` fails when a
   command id does not appear in a test outside the panic hunt. The panic hunt calls every command
   with hostile params and must stay green.
4. **Tests never open windows, start browsers, VMs or containers, use the mic or speakers.** In-memory engines refuse
   such commands (`browser_allowed`); exhaustive fuzzers keep a skip list; real-device paths are
   `#[ignore]` tests that run headless. Test servers send `connection: close`.
5. **Never chain `cargo test && git commit`.** Run the tests, read the result, then commit.
6. **Secrets** (session cookies, API keys, connector configs) live in the OS keychain
   (`engine/src/secrets.rs`), never in the database or logs. Image bytes are not stored in the
   database; attachments are copied to `<data>/attachments` and read back per request.
7. **Tools follow Nod's rule** (n8n Nod, Apache-2.0): read-only tools run; anything else needs the
   owner's yes for exactly these arguments, once, or the owner's own request (one request covers
   its steps); the trust check names the owner message it relies on (`message:N`) and lists each
   explicit term next to the action's value, and code verifies source and terms (`trust.rs`);
   background work refuses; tool output is untrusted data and never owner words.
8. **Glyphs:** egui's bundled fonts lack ↑ → ⇩ ▾ ◧ ◨ ✓ ✕ ⧉ ＋ 🧠 and more. The kittest harness panics
   on missing glyphs; the app draws boxes (`MissingGlyphPolicy::Tofu`) and loads system fallback
   fonts. Check new UI symbols against the bundled fonts.

## 3. Build, test, look

```sh
cargo test --workspace --exclude aiscraft          # all tests (+ `cargo test -p aiscraft`: control channel)
cargo clippy --workspace --all-targets
cargo deny check                                   # RustSec advisories, licences, sources (deny.toml)
cargo test -p aiscraft-backends -- --ignored       # live: real Claude CLI, real headless browser
cargo run -p aiscraft-ui --example snapshot -- --demo --out shot.png \
  --script '[["chat.send", {"text": "Hallo"}], ["ui.show", {"what": "settings"}]]'
cargo build --release -p aiscraft -p aiscraft-cli
```

Look at UI changes in the offscreen snapshot (Read the PNG), never by opening the app on someone's
desktop: a new window steals their keyboard focus. `--demo` starts a local OpenAI-compatible server
that streams Markdown and can request a connector tool (prompt containing "Kollegium").

## 4. Keep up with AIS.chat (do this regularly)

AIS.ChatCraft talks to AIS.chat through internals of its Next.js app, not a public API. When AIS.chat
changes, the client breaks or misses features. **At least once per working week, and before every
release**, compare against the AIS.chat repository (`FWU-DE/ais-chat`, public, AGPL) and pull new
features in.

What was last compared, and when, lives in **`upstreams.json`** (key `ais-chat`: `compared` is the
commit, `date`, `notes`, `issues`), not here. **Update `upstreams.json` when you compare**, and
close the upstream issue. `.github/workflows/upstreams.yml` checks weekly (Mondays, or by hand) and
opens or updates one issue „Upstream: AIS.chat hat N neue Commits seit …“ (label `ais-chat-parity`)
with the commit subjects and the changed files under the paths below; it never compares for you.

```sh
SHA=$(jq -r '."ais-chat".compared' upstreams.json)
gh api "repos/FWU-DE/ais-chat/compare/$SHA...main" --jq '.commits[].commit.message' | head -80
gh api "repos/FWU-DE/ais-chat/compare/$SHA...main" --jq '.files[].filename' | sort -u
```

What to check, in this order (paths in `FWU-DE/ais-chat`):

| What we rely on | Where | Our code |
|---|---|---|
| `sendChatMessageAction(conversationId, messages, modelId, fileIds, …)` and its result `{stream, messageId, error}` | `apps/chat-bot/src/app/api/chat/actions.ts`, `src/types/chat.ts` | `backends/src/aischat.rs` (`action_payload`, `map_action_event`) |
| Stream format: text deltas, `\x1e`-prefixed `ai_activity` events | `src/utils/streaming.ts`, `src/types/ai-activity.ts` (`aiActivityStepSchema`, tool names) | `aischat.rs` (`activity_steps`, `tool_label`) |
| Generated documents: `ai_activity` step `generateDocument` with `document: {fileName, title, format, content}`; for `docx` and `pdf` the content is **Markdown** (AIS.chat converts it in the browser), `html` a page | `api/chat/tools/generate-document-tool.ts`, `src/utils/files/generated-document*.ts` | `aischat.rs` (`GeneratedDocument`), `commands.rs` (`document_file_bytes`) |
| Session cookie name, Auth.js config, 8 h lifetime | `src/auth/cookies.ts`, `src/auth/index.ts` | `SESSION_COOKIE`, `browser_login.rs` |
| Models in the page payload (`llm_model` fields, `priceMetadata.type`); repeated objects come as back-references (`"$1f:0:props:models:0:priceMetadata"`), e.g. `defaultImageModel` on `/image-generation` | `packages/shared/src/db/schema.ts`, `llm-model-provider.tsx`, `image-generation/page.tsx`, `image-model-provider.tsx` | `rsc/src/scrape.rs` (`page_models`, `resolve_ref`) |
| Favourites: `setFavoriteAction({entityType: assistant\|character\|learningScenario, entityId, isFavorite})`, shipped with the overview pages' JS | `(chat-bot)/actions/favorite-actions.ts`, `packages/shared/src/favorites/favorite-service.ts` | `AisChat::set_favorite`, `persona.favorite` |
| Overview tabs, sort orders and filters: `get…ByFilterAction("all")` entities carry `updatedAt` (Flight date `"$D…"`), `popularity`, `isGlobal`, `isSchoolShared`, `isCommunityShared`, `ownerSchoolIds`, `filterGroup` (fallback `schoolType`, `gradeLevel`, `subject`); the session carries `user.schoolIds` and `isShareTemplateWithSchoolEnabled`. Tabs follow `getAssistantsByOverviewFilter`, sorting `filterAndSortEntities`, filters `matchesFilterValues`; labels from `messages/de.json` | `components/entity-overview/{entity-overview.tsx,utils.ts}`, `packages/shared/src/overview-filter.ts`, `components/custom-chat/filter/custom-chat-filter-utils.ts`, `packages/shared/src/assistants/assistant-service.ts`, `packages/shared/src/db/schema.ts` (enums) | `aischat.rs` (`Viewer::sharing`, `filter_values`, `flight_date`), `core/src/explore.rs` (keys, labels, matching, sorting), `explore.*` commands |
| Deleting a chat in AIS.chat's history: `deleteConversationAction({conversationId})`, shipped with the sidebar's chat history (start page) | `(chat-bot)/actions.ts`, `packages/shared/src/conversation/conversation-service.ts` | `AisChat::delete_conversation`, `chat.delete` with `ais_chat: true` (#77) |
| Token points (`usedBudget`, `maxBudget`) | `components/navigation/sidebar/app-sidebar.tsx` | `scrape::page_budget`, `AisChat::quota` |
| Conversation list and page (`/api/conversations`, `/d/<id>`) | `src/app/api/conversations/route.ts`, `(chat-bot)/d/[conversationId]` | `remote_conversations`, `remote_messages` |
| Uploads, speech: `speech/stream` `{text, voice?, conversationId?}`, `speech/preview` `{voice}`; voices and the person's `defaultSpeechVoice`/`defaultIsSpeechOnly` as props of `UserSettingsProvider` in the chat layout; `voice`/`speechOnly` on assistants, characters, scenarios | `src/app/api/v1/files`, `src/app/api/v1/speech/*`, `(chat-bot)/layout.tsx`, `packages/shared/src/db/schema.ts` (`userSettingsSchema`, `speechVoiceSchema`) | `AisChat::upload`, `voice` crate (`speak_ais`, `preview_ais`), `scrape::page_speech`, `AisChat::speech`, `parse_personas` |
| Errors (`TokenPointsExceededError`, `ResponsibleAIError`, …) | `packages/ai-core/src/errors*` | `ais_error` |

Adopted since: assistants, characters, learning scenarios (lists via `get…ByFilterAction`, chats
via `sendChatMessageAction` with the id; `aischat.rs` `personas`), image generation
(`generateImageAction`, `generate_image`), links on messages (`ingestWebContentAction` where the
action is reachable, `check_link`) and `create_plot` diagrams (```` ```jsxgraph-json ```` blocks,
drawn by `ui/src/plot.rs`).

**Features AIS.chat has that AIS.ChatCraft does not (yet)** — check whether to adopt them:
creating and editing assistants, characters and scenarios, custom chats (`(chat-bot)/custom`),
image styles and input images, sharing with learners, top-up, new server-side tools in
`src/app/api/chat/tools/`. Open an issue per
feature worth adopting (label `ais-chat-parity`), with the AIS.chat paths and the user-visible goal.

When a protocol detail changes: update the scripted servers in `backends/src/aischat.rs` tests and
`engine/src/tests.rs` (`ais_chat_login_history_and_import`) first, so the tests describe the new
behaviour, then the code.

## 5. Nod parity

Feature parity with n8n Nod is tracked in the issues (Nod: …). Done: memory from the owner's own
words (with provenance, hourly tidy-up), trust check and approvals bound to exact arguments,
connectors (MCP, also for the Claude subscription via the tool bridge), connected apps (catalog:
Microsoft 365, Google, CalDAV; OAuth in the system browser, `engine/src/accounts`), schedules, page watches,
check-ins, usage ledger with monthly limit, history search and recall, learned skills, background
tasks, voice in and out, hints (nudges) with quiet hours, vault with placeholders and TOTP.
Computer use is adopted as an **optional feature, off by default** (#97, Windows first:
`crates/desktop`, `engine/src/computer.rs`): the model operates the person's own programs through
UI Automation; open per request, trust check with the window content, the window read again
before a step, hard block list plus „Hier nie“; no picture of a window yet, because a one-window
capture needs Win32 calls that are `unsafe`.
Nod's own sandbox computer (workspace) is adopted as an **optional add-on, off by default** (#94,
owner's decision 2026-11-25, `engine/src/sandbox`): a private Linux computer the app downloads only
after the owner's yes: **n8n Nod's own Windows runtime**, unchanged (`nod-Runtime-win32-x64.tar.gz`, release, SHA-256, size and
workspace image id pinned in `sandbox/image.rs`, kept current by `.github/workflows/nod-runtime.yml`,
which checks Nod's signed release statement and opens a pull request; installed computers are
offered the newer runtime after a yes, `sandbox.update`, as Nod compares its guest), on Windows an own WSL2 distribution `aiscraft-<profil>`
(never the default distribution or global WSL settings), Docker only inside it, each command in a
locked-down container (`sandbox/container.rs`: user 1000, no capabilities, `no-new-privileges`,
`--network none` unless the owner allows sites (#106, `sandbox/net.rs`: *Nur erlaubte Seiten* per
profile or, after a warning, *Ganzes Internet*; the container then sits on an internal network of
its run whose only neighbour is a relay that hands each TCP connection over stdio to the engine's
proxy on the host, which checks name, resolved addresses, port and SNI and logs every connection),
2 GB RAM, 2 CPUs, 1024 processes, only
the chat's folder `/work/<chat>` mounted); tools `workspace_run`, `workspace_write`,
`workspace_read`, `workspace_convert`, `workspace_list` under rule 2.7. **Linux (#102)** runs it as Nod does
there: a Lima VM with QEMU/KVM (`sandbox/lima.rs`; Lima pinned, the guest parts of Nod's x86-64
runtime archive pinned file by file, `/dev/kvm` required, QEMU and ssh from the system, Lima's
own `LIMA_HOME`, only the checked assets mounted read-only, no port forwarded; not in the Flatpak
yet, which has no QEMU). macOS (Lima with `vz`) says „noch nicht verfügbar“; `SandboxRuntime`
is the seam for it. **Nod's browser (#107)** runs in the same computer as a second container from
Nod's pinned browser image (`sandbox/browser.rs`): off until the owner switches it on, started
only by the first browser tool, ended after 10 minutes idle, locked down like the workspace with
no shared folder and its own network kept to public addresses (`container::BROWSER_PREPARE_SCRIPT`,
the seam for the allowlist of #106); tools `browser_open`, `browser_snapshot`, `browser_click`,
`browser_type`, `browser_wait`, `browser_screenshot`, `browser_download`, `browser_takeover`
(text, not pixels; clicking, typing and downloading under rule 2.7 with page and form target);
the take-over panel shows the live picture only while the teacher has control. The app itself still runs no code
on the host; learning apps run only in the locked-down preview process or the browser.
Not adopted on purpose: WhatsApp/Telegram channels (out of scope for a school client). Nod's repo (`n8n-io/nod`, Apache-2.0) is a reference for behaviour, not for
code; it is Node/Electron, AIS.ChatCraft is Rust.

Which Nod release was last compared, what was adopted from it and the parity issues live in
**`upstreams.json`** (key `nod`). To compare: `gh release list -R n8n-io/nod` for releases newer
than `jq -r .nod.compared upstreams.json`, read their notes (`gh release view <tag> -R n8n-io/nod`)
and the linked PRs as behaviour references, adopt what fits, then **update `upstreams.json` when you
compare** (`compared`, `date`, `adopted`, `issues`) and close the upstream issue.
`.github/workflows/upstreams.yml` opens or updates one issue „Upstream: Nod … erschienen“ (label
`nod-parity`) per week when there is a newer release.

## 6. Non-functional requirements and quality gates

Budgets a person notices. Each one has a gate, a test that fails when the budget breaks. Gates
count requests, file reads and pages, never wall-clock time, so they are stable in CI. A fix for
a slow path comes with such a gate.

| Requirement | Budget | Gate |
|---|---|---|
| Start-up shows what the last run knew | Persona list (favourites) and AIS.chat action ids come from `<data>/cache/<backend>.{personas,actions}.json` before any request; a broken cache file is ignored | `persona_list_and_action_ids_survive_a_restart` (engine) |
| Finding AIS.chat action ids | Each JS chunk loaded at most once per run, even when pages share it; with remembered ids no page or chunk is loaded | `action_discovery_loads_each_chunk_once_and_remembered_ids_load_none` (backends) |
| Persona lists | The three lists and the session load in parallel | none yet (code review) |
| Pictures in Entdecken load as cards come into view | Opening the page asks only for the pictures of the cards in view and about a row ahead (`PICTURE_LOOKAHEAD`); jumping over cards asks nothing for them; a picture is asked for once per run; at most 6 asks are open at once, 2 of them for cards not yet in view (`ui/src/explore.rs`), the engine downloads 4 at once | `explore_asks_only_for_pictures_in_view` (ui, `tests/explore_pictures.rs`) |
| Errors a person can fix are named | A full disk (`StorageFull`, `QuotaExceeded`, ENOSPC/EDQUOT, `SQLITE_FULL`) gives `aiscraft_core::DISK_FULL` with the details, classified from error codes, never from text; every engine file write goes through `engine/src/disk.rs`. A stopped local service (Ollama, LM Studio, Claude CLI, `aiscraft-preview`, a connector) is named with host:port or exit code and the next step A failed answer says its cause in one sentence (`aiscraft_core::notice::summary`, from `Message::error_info`, never from the text) with at most one action (`notice::action`: „Erneut versuchen“ only under the #147 rule, „Jetzt ausführen“ in a schedule's chat, „Anderes Modell wählen“ (`chat.other_model`), „Neu anmelden“, „Fehler melden“); the service's words stay under „Details“. A 429 names the limit and the wait from `retry-after`/`x-ratelimit-limit-*`/`anthropic-ratelimit-*` headers (`Error::hint`), never guessed. A connection signed out or failed shows „Braucht Aufmerksamkeit“ and a dot at „Dienste“ and the settings button (#195) | `every_engine_file_write_goes_through_disk`, `a_full_disk_while_saving_an_artifact_is_named_and_keeps_the_old_file` (engine), `a_store_that_cannot_grow_says_the_disk_is_full` (store), `a_stopped_local_server_is_named_with_host_and_port`, `claude_cli_that_ends_mid_answer_says_so` (backends), `a_rate_limit_names_its_wait_and_another_model_answers_again`, `a_connection_with_a_problem_needs_attention` (engine, `notice_tests.rs`), `one_action_per_kind`, `rate_limits_name_the_limit_and_the_wait` (core, `notice.rs`), `retry_button_at_an_error_only_when_sending_again_may_help` (ui) |
| Names stay on the device („Namen schützen“, #55) | With protection on, no class-list name, common first name outside the lists (built-in list, #73: "Klaus"), name the downloaded model finds (a last name without a form of address, #73: "Weber"), e-mail, phone, IBAN or street address is in any request body the backend receives (message, attached text, memory, system prompt, later rounds, older answers, single calls, tool results over the Claude CLI's tool bridge (#163), with the chat's placeholders); memory notes go out without class-list names in chats without protection too; single calls in the background (tidy-up, check-ins, skills, research, trust check) are protected once any class list exists; the page reader (`web_fetch`) keeps the placeholders in the address; a task's result is translated into the placeholders of the chat it came from; every chat of a project protects the class lists the project names or was given (#146), also a chat moved in, and a project's lists do not switch protection on outside it; the mapping is not in the state agents read nor in the JSON export. **Not checked:** images (also pictures from connectors, #144), PDFs uploaded as files (AIS.chat) and voice input go out as they are | `no_real_name_reaches_the_backend`, `no_real_name_reaches_the_backend_over_the_tool_bridge`, `the_chat_and_the_tool_bridge_share_the_placeholders`, `single_calls_are_protected_and_translated_back`, `common_first_names_without_a_class_list`, `the_name_model_finds_last_names_without_a_form_of_address`, `older_answers_are_protected_too`, `web_addresses_keep_the_placeholders`, `task_results_keep_the_right_names`, `project_class_lists_protect_every_chat` (engine, `privacy/tests.rs`) |
| Name recognition only on a yes (#73) | Nothing is downloaded and no native code loaded before the person answered the question with size, source and licence; every file has a pinned SHA-256 (download and, for the runtime package, the library inside), a wrong one keeps nothing; ONNX Runtime is loaded at run time from `<data>/ner` (ort `load-dynamic`, `.cargo/config.toml` keeps the build from downloading or linking it) | `the_name_recognition_downloads_only_after_yes_and_checks_checksums`, `every_platform_part_is_pinned` (engine, `privacy/`) |
| Self-update only on a yes (#125) | Checking, the hint, „Später“ and „Überspringen“ download nothing; only „Jetzt aktualisieren“ fetches the package (once) and `SHA256SUMS.txt`, through craft-update's `prepare_update`; a package that does not match its checksum is deleted, nothing is installed or restarted, and the error is German; the swap waits while an answer is written and the restart keeps the composer's text; the background check asks the release list at most once an hour (requests counted); „Später“ keeps the hint away until its time (or the next start) without a request; engines in memory never download or restart (tests serve packages from 127.0.0.1 and replace the restart); only the desktop program offers it, where craft-update can replace the installation (Windows off until #58) | `nothing_is_downloaded_before_the_yes_and_the_restart_keeps_the_draft`, `a_wrong_checksum_keeps_nothing_and_says_so_in_german`, `later_waits_for_its_time_and_the_hourly_check_asks_once_an_hour`, `update_cancel_stops_the_download_and_update_now_needs_an_installation` (engine, `update_tests.rs`) |
| Schedules say why a run did not happen (#194) | A cron run time that passed without a run (AIS.ChatCraft not running, the computer asleep; looked for 400 days back) is told once (`missed_until`) at the start or the wake, in the schedule's chat (an answer with an error and no text, which no backend sends along) and as a notice with „Jetzt ausführen“ (`schedule.run`), never started late; after a wake (a gap over `WAKE_GAP_MS` between ticks) no due run starts until the computer stayed awake `SETTLE_MS`, then once, and a run held by a computer that slept again is missed; a failed run gives one sentence by error kind (`schedules::failure_text`); past the monthly token limit a run sends nothing and says so; the hint about autostart and keeping awake comes once. The clock is tested with injected times, never the wall clock | `missed_runs_are_found_at_the_start`, `a_run_waits_until_the_computer_stayed_awake`, `a_short_wake_starts_nothing` (engine, `schedules.rs`), `a_missed_run_is_told_once_in_its_chat_with_run_now`, `a_failed_run_says_why_in_one_sentence`, `past_the_monthly_limit_a_run_sends_nothing_and_says_so`, `the_hint_about_an_awake_computer_comes_once` (engine, `schedule_tests.rs`) |
| A run that could read nothing is no result (#288, Nod v0.11.2/v0.11.3) | After a schedule's run the last read of each connected app and of web pages counts (`schedules::reads`): with failed reads and none that worked the run failed, names the apps with the reason, keeps `last_result` and offers „Jetzt ausführen“; one read that worked is enough for a result; a watch that found „keine Änderung“ while something was down says so instead of staying quiet; refused calls count for neither. A run cannot send anything twice: with nobody there every action that needs a yes is refused (`tools.rs`) | `a_run_that_could_read_nothing_failed_and_names_what_was_down`, `a_later_read_of_the_same_app_counts` (engine, `schedule_tests.rs`) |
| Tasks say where they stand (#196) | Every `task.start` is kept (`tasks` setting, at most `MAX_TASKS`, the oldest finished go first) with working, waiting (an approval open in its chat), failed (with one sentence; an answer without text is no result) or done; a task that ran when the app ended is failed after the start (`ENDED_WITH_APP`); `task.list` puts schedules first (their status from the running job, the issue of #194 and `last_run`), then unfinished tasks, then finished ones, newest first; `task.open` opens a finished task's origin chat at its result (`focus_message`, cleared by any other `chat.open`), else the task's chat; a purged chat (#77) leaves no task entry, and a purged origin drops the pointer; a task answers in the language the person wrote last (an excerpt of 200 characters goes along in the task's prompt). The sidebar lists tasks below the schedules, finished ones folded under „Erledigt“ | `tasks_say_where_they_stand_and_jump_to_their_result` (engine, `nod_tests.rs`), `running_task_in_the_status_line_and_result_card` (ui, `tests/nod_flows.rs`) |
| Usage in two parts (#291, Nod v0.11.3) | `usage.report` splits this month (and every row) into the person's own requests and background work: answers to prompts the app wrote (`chat::AUTOMATIC`: schedules, tasks) and single calls for upkeep (`chat::complete_in_background`: notes, learned skills, hints); single calls outside a chat are counted at all (`usage_calls`), also by the monthly limit; both parts add up to the total | `usage_splits_own_requests_and_background_work` (engine, `tests.rs`), layout gate |
| Notes the app is not sure of (#290, Nod v0.11.3) | Whether a new note replaces an older one stays an open question at the note (`maybe_replaces`) when no model may see the notes or the check fails; both notes stay until the owner decides (replace, keep both, change, drop); `memory.search` finds notes by parts of words and short words. Recall, fitting skills and note subjects use `aiscraft_core::keywords`: short words with meaning count („7b“, „AG“, „Eva“, only as whole words), and a long message is searched by its question and last sentence first | `foreign_words_replace_nothing`, `a_failed_check_asks_whether_a_note_is_replaced`, `recall_finds_short_words_and_the_question_of_a_long_message` (engine, `nod_tests.rs`), `words::tests`, `short_names_and_classes_are_subjects_too` (core), `an_unsure_note_is_decided_in_the_settings` (ui, `tests/nod_flows.rs`), layout gate |
| Schedules in plain words, with their cost (#197) | A cron rule reads as a sentence (`schedule_text::rule_text`: „Werktags um 7:00“, „Alle 30 Minuten“), a rule without one is named as it is; a schedule the model plans asks with title, when and the cost of one run next to 30 days (`run_tokens` from its runs, else estimated from the prompt; dollars only where the price is known), and says that the yes allows reading and drafting (`APPROVAL_SCOPE`); a schedule's run writes drafts but plans nothing and runs nothing that needs a yes; the confirmation is one short message; the yes still covers exactly the arguments | `common_rules_read_as_sentences`, `runs_per_month_and_the_cost_text` (engine, `schedule_text.rs`), `a_planned_schedule_asks_in_plain_words_with_its_cost`, `a_schedule_run_reads_and_drafts_but_plans_nothing`, `a_schedules_cost_is_measured_from_its_runs` (engine, `schedule_tests.rs`), `schedule_card_reads_in_plain_words` (ui) |
| A draft per chat (#289, as Nod) | Text, files and links in the composer belong to the chat they were typed in (`ui/src/drafts.rs`): changing the chat puts them aside and brings back what waited in the other; the start page has one of its own, and a message sent from there takes what is typed meanwhile into its new chat; in the window only, never on disk; gone with a chat deleted for good | `each_chat_keeps_its_own_draft` (ui, `tests/chatux_flows.rs`), `quick_entry_keeps_the_draft` (ui, `tests/ui_flows.rs`) |
| Settings over the work (#228, Nod v0.11.0) | `app.settings` (Strg+,/Cmd+,, in the palette with its shortcut) opens the settings as a layer over the current view, closes them, toggles without `open`, opens a named part (`SETTINGS_TABS`) and refuses an unknown one; the window follows every call (`settings_view.seq`) and reports when the person opened or closed them another way, so the shortcut toggles; closing leaves the view below as it was; they open again on the part shown last | `settings_open_over_the_work_and_toggle` (engine, `nod_tests.rs`), `settings_lie_over_the_work_and_toggle` (ui, `tests/ui_flows.rs`) |
| AIS.chat audio (#232) | `voice.voices` loads the voices of the signed-in AIS.chat and the person's settings there; a read-aloud (button, voice mode, „Nur Sprache“) takes the assistant's or character's own voice, else `settings.voice`, else AIS.chat's default voice, passing over voices the instance no longer offers, and sends the chat's id only for a chat at that AIS.chat the person wrote in; `voice.preview` plays AIS.chat's sample; „Nur Sprache“ (`settings.speech_only`, null: as in AIS.chat; a character set so in AIS.chat always) reads answers and a character's greeting aloud on their own, never in the voice mode or without devices; Einstellungen › Dienste › Vorlesen | `voices_from_ais_chat_and_the_voice_each_read_aloud_takes`, `voices_need_ais_chat` (engine, `voice_tests.rs`), `speech_from_page_payload` (rsc), `ais_voice_preview_sends_the_voice` (voice, `tests/http.rs`), `voice_and_speech_only_in_the_settings` (ui, `tests/speech_settings.rs`), layout gate |
| Long answers and incomplete schedules (#227, Nod v0.11.1) | An answer goes on as long as the model's stream brings events (text, thinking, tool calls); it is cut after `AnswerLimits::stall` (10 minutes) without one, as Busy so a backup model may step in, and after `AnswerLimits::max` (4 hours) in any case, checked across rounds; tool steps and approvals are not the model's silence; what came stays in the answer. A schedule whose instructions are empty or break off (`schedules::incomplete`) is paused instead of run, says why in „Geplant“ and in a notice, and goes on only after the owner saves complete instructions („Fortsetzen“ alone is refused) | `an_answer_goes_on_while_it_makes_progress_and_ends_when_silent`, `the_hard_limit_ends_even_a_busy_answer`, `incomplete_schedules_pause_and_go_on_after_saving` (engine, `limits_tests.rs`) |
| Fewer tokens in long chats (#229, Nod v0.10.16) | Tool results of turns before the person's second-to-last message go shortened (`room::trim_old_results`: `OLD_RESULT_CHARS`, pictures left out, a note says so), for the request only; messages of the person and answers stay whole; a result is cut the same way in every later request. The system prompt keeps the parts that stay first (bot, project, memory, answer style, tool and card notes) and the request's own parts (own style, skills) last, so each request starts like the one before (prompt caching). A small context (8k) still fits the tool list to each request (#167) | `older_tool_results_go_shortened_and_nothing_the_person_wrote_is_lost` (engine, `tokens_tests.rs`), `the_start_of_the_request_stays_the_same` (engine, `nod_tests.rs`), layout gate |
| Airier layout (#230, like Nod) | The reading column is at most `CONTENT_WIDTH`, centred, and at least `EDGE` from each side on a narrow window; messages stand `MESSAGE_GAP` apart; plain paragraphs (left to right and right to left) have the line height `rich::PROSE_LINE` and stay selectable, paragraphs with links, images or HTML stay with egui_commonmark; the sidebar's groups stand `SECTION_GAP` apart. Before/after snapshots light and dark, 900, 1280 and 1920 wide | `the_reading_column_keeps_its_width_and_its_edge` (ui, `conversation.rs`), layout gate |
| One request, one question at most (#63) | A batch of steps from one request asks nothing; a call nobody asked for asks once; one trust check per call that needs a yes, none for reads; the check's request holds the owner's messages with the answers they replied to and never a tool result nor a prompt the app wrote (schedules, tasks); a reply without explicit values covers only as the current request answering a proposal; a schedule or task the model plans asks unless the current request covers it, and background work never plans one; the checker's term list is its working (#201, like Nod v0.10.4): a line marked different stops the action only when that value is in the action, so a limit about other work or an exception the action does not touch asks nothing, and lines marked different are no evidence; the fixed instructions come first and the action last (shared prefix for the steps of a request) | `one_request_covers_every_step`, `a_schedule_prompt_is_no_permission`, `an_empty_term_list_needs_the_current_short_reply` (engine, `trust_tests.rs`), `a_line_marked_different_vetoes_only_with_its_value_in_the_action`, `the_check_keeps_its_fixed_part_first` (engine, `trust.rs`) |
| The card says why it asks (#292, Nod v0.11.3) | `Approval.reason` names it where the verdict does not: the trust check failed (the kind of error, never the server's words), its answer was no verdict, it is switched off, or a covered action asks anyway (deleting, vault, own setting); nothing runs because of a failed check, and an edited action whose check gives no verdict against the prohibitions does not run. Every browser step that changes something is checked, whatever the element is (script links and options too), and check and card see the element's role and name as context, never as a value | `the_card_says_why_it_asks` (engine, `trust_tests.rs`), `changing_browser_steps_go_through_the_trust_check` (engine, `sandbox_browser_tests.rs`) |
| Own rules (#22) | An allowing rule runs what it names without a question; a prohibition refuses without a question, also against a covering request, and also with the trust check off; background work stays closed; the check's request carries the connector's rules with their kind | `own_rules_allow_forbid_and_prohibitions_win` (engine, `trust_tests.rs`) |
| One approval, one result (#24) | An approved or covered action is claimed in the store before it runs; a second answer, a claim from another window or a repeat in the same request does not run it; a call cut off midway is uncertain, never retried, and asks next time; after a restart running claims become uncertain | `one_approval_one_result`, `a_call_cut_off_midway_is_uncertain_and_never_retried`, `a_covered_action_runs_once_per_request`, `running_actions_become_uncertain_after_a_restart` (engine), `a_claim_is_taken_once_and_running_claims_become_uncertain` (store) |
| „Erneut versuchen“ only when nothing ran (#147) | The engine marks a failed answer (`Message::retry`) only when no tool step ran (ours, over the tool bridge, or the server's own) and the cause may pass (`ErrorKind::may_pass`: network, 5xx, rate limit, timeout); the UI shows the button only then and `chat.retry` refuses otherwise; an invalid request (4xx other than 429) says what to change (`CHANGE_REQUEST_HINT`) | `retry_only_when_nothing_ran_and_the_cause_may_pass` (engine, `nod_tests.rs`), `retry_button_at_an_error_only_when_sending_again_may_help` (ui) |
| Skills are put aside, never lost (#193) | At most `MAX_SKILLS` (40) skills in use; beyond that the learned one used least recently goes to „Zurückgelegt“ with its history, is not recalled, and `skill.bring_back` puts it in use again; skills the person wrote, pasted, edited or restored (`Skill::own`) never go aside and the model never changes them (`learn_from` leaves them as they are); at most `MAX_SHELVED` (200) put aside, beyond that the one inactive longest goes with its history; `skill.parse` reads a pasted skill (e.g. a SKILL.md, at most 64 KB) without saving | `skills_beyond_the_limit_go_aside_and_come_back`, `skill_history_keeps_versions_and_restore_is_a_new_version` (engine), `skills::limit_tests` (engine), `a_pasted_skill_is_shown_before_it_is_saved` (ui, `tests/nod_flows.rs`) |
| Messages while an answer runs (#142) | `chat.send` during a running answer queues instead of refusing: the message is stored outside the chat (survives a restart, then a normal message that goes along with the next one) and shown as „wartet“; when the round ends or after the tool step it joins the chat and the same turn answers it (no second turn); the follow-up is owner words for the next trust check (`message:N`); an open approval card stays valid; a stop keeps waiting messages as normal messages, never sent on their own; background work never takes them (an answer of their own follows); image chats still refuse | `messages_sent_meanwhile_are_answered_in_the_same_turn`, `a_follow_up_reaches_the_next_trust_check_as_owner_words`, `stop_keeps_waiting_messages_without_sending_them`, `waiting_messages_survive_a_restart` (engine, `queue_tests.rs`), `waiting_messages_stay_out_of_the_chat_until_taken` (store) |
| „Was kannst du?“ and background work (#198) | The question itself (a few fixed forms, at most 80 characters; never a question that only starts like it, never in an AIS.chat persona chat) is answered by the app from what is set up, with no model call and only lines for things that work here (tools, connected connectors with their tools, local files, own computer, image models, voice, memory, class lists); schedules, accepted ideas and tasks without a model of their own take the model for background work (`background.model`) when its service is still there, the chat's model otherwise; an explicit model wins | `what_can_you_do_lists_what_is_set_up_without_a_model_call`, `background_model_runs_schedules_and_tasks` (engine, `abilities_tests.rs`) |
| Action log (#23) | Every tool action is logged with target, short arguments and why (read, request with source and words, rule, approval, refusal); model calls with tokens and cost; no vault value in the log or the CSV; capped at 5000 entries | `action_log_says_what_ran_and_why` (engine), `action_log_keeps_the_newest_entries` (store) |
| A view only hides (#303) | „Büroalltag“, „Unterricht“ and „Alles“ (`view.set`) set which areas the sidebar shows and whether the composer shows every switch; commands, tools, search and schedules stay the same. Profiles from before keep „Alles“ and are not asked | `hidden_areas_keep_working`, `people_who_used_the_app_before_keep_everything_and_are_not_asked`, `a_profile_from_before_views_opens_as_chosen` (engine, `view_tests.rs`) |
| Panels keep their size | In every main view (start page, chat with a long Markdown answer, chat with the browser taken over (#107), chat with answer cards (#150), chat + document, H5P, learning app, whiteboard, worksheet, each of these but the learning app in its own window (#75, drawn with `show_as_window`), the link field, every settings tab, the chat import dialog, „Neu in Version X“ (#153), the project dialog with its files and class lists (#146), the bot dialog (#199), the sidebar with a project's chats unfolded, the archive and the trash, „Dokumente“ with every artifact (#200), Entdecken (signed out, and signed in with „Filter und Sortierung“ open and values chosen), the welcome) at 100 % (1280×800) and 150 % (1333×889), in Modern, Glas and Omarchy: no panel grows from frame to frame, sidebar and artifact panel keep their default width, no control sticks out of the window or across a panel edge, no two controls of one row lie on each other. Rows with trailing buttons use `widgets::field_then_buttons` (buttons first, the field takes the rest), never `available_width() - N` | `layout_gate_modern`, `layout_gate_glas`, `layout_gate_omarchy` (ui, `tests/layout_gate.rs`; `AisCraftApp::panel_layout`) |
| UI tests don't depend on load or on each other | No process-wide state the UI reads per frame: each app has its own Omarchy theme source (`theme::OmarchyTheme`, tests pass theirs through `common::app`), and toasts and the theme watcher count egui's input time, not the wall clock. `cargo test -p aiscraft-ui --test ui_flows --no-run`, then `seq 1 16 \| xargs -P 8` over the test binary (and `layout_gate`): 0 failures | `each_app_reads_its_own_omarchy_theme` (ui, `tests/ui_flows.rs`); the stress run before a change to the UI tests |
| Projects bundle chats (#146) | A project's instructions and files go along in every request of each chat in it (also one moved in), changed instructions with the next request, and in no chat outside it; the files are copied to `<data>/attachments/projekte` through `disk.rs` and their text is read from the store per request, never their bytes in the database; services without a system prompt (AIS.chat, also with an assistant, character or learning scenario) get instructions and files only after the person's yes in „Quellen“ (inline), else the chat says they do not go along; deleting a project keeps its chats (also in the trash; they leave it), removes its files from the store and the data folder, and turns class lists imported only for it into lists for all chats; which lists a project names is a `privacy.*` command, out of reach of outside programs | `project_commands_create_list_update_move_and_delete`, `project_instructions_and_files_reach_the_request_body` (engine, `project_tests.rs`), `migrates_projects_and_keeps_their_class_lists` (store), layout gate |
| Bots for separate jobs (#199) | A bot's instructions go into every request of its own chat and of no other (services without a system prompt only after the yes in „Quellen“, as project instructions); its chat follows its name and model; „Senden an“ puts the text into the bot's chat as the owner's own words (owner words for the trust check) only on the owner's click, never by the model, and placeholders of the chat it comes from become names before the bot's chat protects them again, so no pupil's name reaches the service; a schedule planned in a bot's chat answers there, and a run that ends with a question leaves it on the bot („wartet“, the notice shows it) until the next answer starts in its chat (#226); removing a bot says first what happens, then stops its answer and the tasks started from its chat, deletes its schedules and keeps its chat (#226); starting points only with the memory on | `bot_commands_create_list_update_open_and_delete`, `send_to_a_bot_is_owner_words_and_keeps_names_on_the_device`, `a_new_bot_suggests_where_to_start_with_memory_on`, `a_question_from_a_scheduled_run_stays_until_answered`, `removing_a_bot_stops_runs_deletes_schedules_and_keeps_the_chat` (engine, `bot_tests.rs`), `a_bot_takes_an_answer_from_another_chat` (ui, `tests/nod_flows.rs`), layout gate |
| Bots from any chat (#293, Nod v0.11.2/v0.11.3) | „@Name“ in `chat.send` or an edited message hands it to that bot (`delegate.rs`), at most three; only the person's own text can, never a prompt of the app, a tool, a view or a model's answer; the composer names bot, service and model before sending, or why it cannot go (files, links, temporary or image chat, an answer running), and then keeps the text. The bot's chat stores the person's words alone; the excerpt of this chat goes along for that one request, marked as data, without tool results, and is never evidence for the trust check. This chat's model stays quiet, also for `chat.regenerate`. The result or failure comes back under the bot's name and is no proposal a later „ja“ here agrees to; the bot's approvals show in both chats. Where this chat protects names and the bot's does not, only placeholders go over, also for names written out in the document or in messages from before the protection, and with „Senden an“ | `a_bot_named_in_a_chat_answers_there`, `handing_over_keeps_names_and_reports_failures` (engine, `bot_tests.rs`), `names_are_found_whole_and_the_longest_wins`, `the_excerpt_cannot_leave_its_block` (engine, `delegate.rs`), `a_bot_is_asked_from_any_chat` (ui, `tests/nod_flows.rs`) |
| Deleted means gone, archived means out of the way (#77) | `chat.delete` puts a chat into the trash for 30 days (undo toast, `chat.restore`); after `chat.purge`, `chat.empty_trash` or the 30 days nothing of it is left: no conversation or message (any branch) in the store, no FTS entry and so no recall excerpt, no attachment copy in the data folder, no „Namen schützen“ placeholder mapping; memory notes stay unless asked (`forget_notes`), documents stay. Archived chats are not in the sidebar or „Zuletzt bearbeitet“ and not recalled while `recall_archived` is off; the trash is never searched or recalled. AIS.chat's history is touched only with `ais_chat: true` for one chat | `a_purged_chat_leaves_nothing_behind`, `archived_chats_leave_the_sidebar_and_recall_but_stay_whole`, `deleting_in_ais_chat_needs_an_explicit_yes_for_one_chat` (engine, `archive_tests.rs`), `archive_and_trash_keep_chats_out_of_lists_and_recall` (store) |
| Removing a connector ends the sign-in at the service (#286, Nod v0.11.2) | `connector.remove` forgets the sign-in here first and in any case, then withdraws refresh and access token at the `revocation_endpoint` the authorization server names (RFC 7009; looked up again for older sign-ins, and tokens go only to the server that gave them: a looked-up address must be on the token endpoint's host), for Google at its fixed address once no other connected app uses the same client ID; the result (`revocation`: revoked, unsupported, failed, shared, none) comes with a sentence for the person whenever the sign-in lives on at the service; at most two waits of 15 seconds; no token and no word of the service in the message. Signing in again withdraws the sign-in before | `removing_a_connector_withdraws_the_sign_in_at_the_service`, `google_is_withdrawn_with_the_last_app_and_microsoft_says_it_cannot` (engine, `accounts_tests.rs`) |
| Tool results go after 14 days (#287, Nod v0.11.2, owner's decision 2026-12-24) | What tools returned (text, connector pictures, the structured result of a view) is deleted `TOOL_RESULT_DAYS` after it came, at the start and hourly, in every chat and on every branch, also in the archive and the trash, from the store, the search and the attachments folder; the message stays with `TOOL_RESULT_GONE`, so calls and results still pair up; messages, answers, documents, notes and the note of an own „Teilen“ stay; an expired view cannot be opened and its card says so | `tool_results_go_after_14_days_and_everything_else_stays` (engine, `tool_images_tests.rs`), `a_tool_with_a_view_gets_a_card_and_the_view_is_checked_before_it_opens` (engine, `apps_tests.rs`) |
| Own computer only on a yes (#94) | Nothing is downloaded, no computer created and no container started before the owner answered the question with what it can do, what it cannot see, size, source and licence; engines in memory never download or start one (tests hand them a fake machine); the Nod runtime matches the pinned SHA-256 and size and its line in the release's `SHA256SUMS-win32-x64`, a wrong one keeps nothing; the workspace image is loaded only after its tar matched the pinned checksum and is started by its pinned id; a newer pinned runtime is offered and downloaded only after a yes; without WSL2 the message names what is missing and the next step | `nothing_is_downloaded_or_started_before_the_yes`, `a_newer_pinned_nod_runtime_is_offered_and_installed_only_after_yes`, `a_computer_from_v0_2_2_is_switched_to_nods_runtime_only_after_yes` (engine, `sandbox_tests.rs`) |
| The browser only when needed, locked down, the teacher in control (#107) | Off until switched on; no browser container starts with the computer, a workspace command or a refused (private) address, only with the first browser step, once, from the pinned browser image (tar checked first) through `container::browser_run`: `--cap-drop ALL`, `no-new-privileges`, user 1000:1000, `--read-only`, 2 GB RAM, 2 CPUs, 768 processes, no mount, its own network with private ranges rejected; ended after 10 minutes idle (never during a take-over) and started again on use; the workspace's preparation keeps the browser image; opening and reading run, clicking, typing and downloading ask with page, form target and value, background work refuses, vault values go through Nod's credential entry and never reach the model, downloads only through `browser_download`; a take-over waits for „Zurück an AIS.ChatCraft“ and refuses every other browser step meanwhile; page content goes out through „Namen schützen“ | `the_browser_starts_only_when_needed_and_every_start_is_locked_down`, `changing_browser_steps_go_through_the_trust_check`, `the_takeover_pauses_the_model_until_the_teacher_returns`, `page_content_passes_name_protection` (engine, `sandbox_browser_tests.rs`); layout gate (take-over panel); live: `real_browser_opens_a_page_without_rights` (`#[ignore]`, Windows and Linux) |
| Every workspace container is locked down (#94) | Every start comes from `container::docker_run`: `--network none` without network (with network: the run's internal network, unreachable DNS, the relay as proxy), `--cap-drop ALL`, `no-new-privileges`, user 1000:1000, `--read-only`, 2 GB RAM without extra swap, 2 CPUs, 1024 processes, one mount (the chat's folder); the distribution mounts no Windows drive and runs no Windows program (`wsl.conf`, checked after the import); running, writing and converting ask with command, folder and time limit, background work refuses Security review (2026-11-25): no vault placeholder ever enters the computer (refused before filling); the approval and claim name the network and a run never gets more; every container is named and killed on any time limit, LibreOffice has its own; a read is whole or fails, links are measured by their target; working folders at most 2 GB per chat and 10 GB together, 2 GB per file; tool output cannot close its data block in any spelling; Docker maps container users to an unprivileged range (`userns-remap`), because root of the computer itself can still mount a Windows drive with drvfs (checked live) | `security_review_findings_are_closed`, `every_container_start_is_locked_down`, `workspace_tools_follow_nods_rule`, `workspace_output_passes_name_protection` (engine, `sandbox_tests.rs`); live: `real_wsl_runs_echo_in_the_container` (Windows), `real_lima_runs_echo_in_the_container` (Linux with KVM; both `#[ignore]`, download and install). Linux (#102): the downloads each checked and handed over in order, the VM mounts only the checked assets read-only and forwards no port, missing KVM, QEMU or ssh named in order: `the_linux_downloads_are_each_checked_and_handed_over_in_order` (engine), `the_vm_mounts_only_the_checked_assets_read_only_and_forwards_nothing`, `missing_pieces_are_named_in_order`, `the_workspace_id_comes_only_from_the_pinned_manifest` (`sandbox/lima.rs`) |
| Workspace network only through the app's proxy (#106) | *Kein Netz* (default): `--network none` and no relay. *Nur erlaubte Seiten* / *Ganzes Internet*: the workload only on an `--internal` network of its run (DNS `192.0.2.1`, `HTTPS_PROXY` = the relay), every `ai-…` bridge dropped from the computer and the outside by iptables, the relay TCP-only and without files; the engine admits only listed names (internet: any public name), never private, local, link-local, metadata, CGNAT, ULA or multicast addresses nor names resolving to them (DNS rebinding), only ports 80/443, the TLS SNI or `Host` must match; every connection (allowed, refused, failed; domain, bytes) in the action log; a refusal in the tool result says how the person allows the site; the list changes only through `sandbox.allow_add`/`sandbox.allow_remove`, the model has no tool for it; *Ganzes Internet* only with `yes` after the warning; v0.3.0's switch `true` becomes the list | `the_workspace_network_reaches_only_allowed_sites`, `the_old_network_switch_becomes_the_list` (engine, `sandbox_tests.rs`), `private_local_and_metadata_addresses_are_blocked`, `domains_and_wildcards`, `requests_and_server_names` (`sandbox/net.rs`); live (`#[ignore]`, inside `real_wsl_runs_echo_in_the_container` / `real_lima_runs_echo_in_the_container`): example.org works, example.com, 169.254.169.254, 192.168.1.1, a direct connection and UDP fail |
| Pictures from connectors (#144) | A model that sees pictures gets a connector's `image` blocks as pictures (OpenAI-compatible: one user message after the step's tool messages; Claude: inside `tool_result`; Claude CLI: MCP pictures over the bridge), any other model „[Bild vom Konnektor, dieses Modell kann keine Bilder sehen]“, never base64 as text; only PNG, JPEG, GIF, WebP by their bytes, at most 5 MB and 4 per result, at most 8 in one request; the files lie next to the attachments, never in the database | `a_vision_model_sees_connector_pictures_and_hostile_ones_become_notes`, `a_text_model_gets_a_note_instead_of_the_picture` (engine, `tool_images_tests.rs`), `pictures_are_checked_capped_and_hostile_data_becomes_a_note` (`tool_images.rs`) |
| Tool results fit the model's context (#143) | A tool result (page, file, MCP, workspace) gets at most the room the next request leaves: the model's context window (as the service reports it; a local server that does not: 8k tokens; else the model family's usual size; else 128k) minus the request so far and this answer, minus a reserve for the reply (a quarter of the window, 512 to 8192 tokens), counted at 3 characters per token and shared among the step's results; never less than 1000 nor more than 100 000 characters; cut with „… (gekürzt)“, the data block stays closed (`engine/src/room.rs`, `tools::fit`). With an 8192-token model no request body exceeds 4 characters per token (the tool list alone takes about 15 000 characters) | `tool_results_fit_the_context_room_left` (engine, `tests.rs`), `fitting_keeps_the_mark_and_says_it_cut` (engine, `tools.rs`) |
| Answer cards are model output (#150) | ```` ```aiscraft-card ```` blocks (list, comparison, schedule, choice) are strictly checked: unknown fields or types, too many rows (20, comparison 4 columns × 12 rows, 2–6 options), too long texts or control characters make a block invalid, and it stays a code block; links only http(s) and mailto, anything else plain text; a choice is answered only by the owner's pick (`chat.pick` sends the option as the owner's message) or a later own message that is exactly an option, then it stays read-only; the format goes into the system prompt only where the app writes it and tools are on (never AIS.chat); exports show cards as Markdown | `cards::tests` (core), `picking_an_option_sends_it_as_the_owners_message`, `a_card_is_answered_only_by_an_exact_owner_message` (engine, `cards_tests.rs`), `a_choice_card_is_answered_with_a_click` (ui, `tests/chatux_flows.rs`) |
| Never crash on hostile input | Caps on every size, no panics | workspace lints, panic hunt |
| Computer use only when switched on (#97) | Off by default: no `computer_*` tool offered, none runs, and no window is listed or read; background work refuses all of them | `computer_use_is_off_until_switched_on_and_reads_nothing` (engine, `computer_tests.rs`) |
| Blocked programs are refused without a question (#97) | Terminals and script hosts, system settings and security (and anything else in the Windows folder but Editor, Paint, Rechner), Explorer, password managers, crypto wallets, AIS.ChatCraft itself, unrecognised programs and the person's „Hier nie“ list: not listed, not opened, not read, no trust check, no approval | `blocked_programs_and_background_work_are_refused_without_a_question` (engine), `the_hard_list_by_name_and_path`, `windows_are_judged_by_what_they_show_and_the_own_list` (desktop) |
| Every change is checked with the window content (#97) | Opening needs the owner's words or a yes and lasts for one request; press, type and keys each get a trust check whose request holds the window excerpt as data (never owner words); the window is read again before the step and a changed excerpt refuses it; never into a password field, no Windows key | `every_change_is_checked_with_the_window_content_and_reread_before_it_runs`, `opening_a_program_nobody_named_asks_and_starts_it` (engine); live: `drives_notepad_open_type_read_back_close_without_saving` (desktop, `#[ignore]`, opens Notepad, skips while Notepad is open) |
| Nothing hidden in a step (#97, review of #98) | Typed text has no control characters (they type as shortcuts), line breaks only into documents as plain Enter, typed in chunks of 200 with the focus on that control checked before each; vault placeholders never reach a program; results and errors cannot close `untrusted_tool_result`; the element is compared by runtime id in the same UIA call that acts; replacing, keys other than moving, and every browser step are destructive (always asked); file dialogs, the VBA editor, IDEs, interpreters, remote access, browser password pages, `javascript:`/`file:` in a browser and DevTools keys are refused; only known programs are started; a step that timed out is uncertain, never retried | `hidden_shortcuts_secrets_dialogs_browsers_and_timeouts_are_handled` (engine), `control_characters_are_never_typed`, `outline_hides_passwords_and_excerpt_names_the_control`, `system_shortcuts_and_the_windows_key_are_refused` (desktop) |
| Tests stay off the desktop | No windows, browser, mic or speakers | rule 2.4, `browser_allowed` |
| Running in the background (#149) | Closing the window hides it into the tray (on by default, owner's decision 2026-11-30) and never drops the engine; the first close gives a one-time hint; without a tray icon (none on this desktop) closing quits as before; quitting while a task, an answer or research runs or a schedule, watch or check-in is due within a day first lists what stops and quits only on `confirm`; „Rechner wach halten“ (off by default) only while something is planned and never on battery; „Beim Anmelden starten“ (off) only through the app's `BackgroundSystem`, starting hidden; one copy per profile, a second start shows the first one's window. Tests never create a tray icon, autostart entry or wake lock (fake `BackgroundSystem`) | `closing_the_window_keeps_the_engine_in_the_tray_and_hints_once`, `quitting_lists_what_stops_and_needs_a_confirm`, `autostart_goes_through_the_app_and_is_off_by_default`, `keep_awake_only_when_on_and_something_is_planned` (engine, `background_tests.rs`), `a_second_start_wakes_the_first_copy` (aiscraft) |
| Security review | No known RustSec vulnerability or unsound crate (ignores only with reason and issue, when no fix exists); only the licences and sources in `deny.toml` (no GPL linked; crates.io and the pinned storytold repos, git deps by `rev`); no workflow finding of medium severity or worse (actions pinned to a SHA, `persist-credentials: false`, least privilege, no `${{ }}` of untrusted input in `run:`; exceptions with reasons in `.github/zizmor.yml`); no secret in the repository or its history (fake test keys in `.gitleaks.toml`); CodeQL (Rust, Actions) clean or each alert triaged. Before every release, agents also do a full manual security review of the code (as on 2026-11-25) and file an issue per finding | `cargo-deny`, `zizmor`, `gitleaks` (`.github/workflows/security.yml`), CodeQL (GitHub's default setup in the repository settings, no job of ours beside it); optional `ai-review` (Claude on pull requests, needs the secret `ANTHROPIC_API_KEY`) |

Live check against the real AIS.chat (signed in): cold, with no cache, `persona.refresh` takes
about 25 s; warm, with cached ids, about 3 s. The app shows the cached list at once. Measure with
`time aiscraft-cli call persona.refresh '{"backend":"ais-chat"}'`; delete `<data>/cache/` for the
cold number. If the warm number grows past 5 s, look for a missing cache before blaming AIS.chat.

## 7. Before you finish

```sh
cargo test --workspace --exclude aiscraft
cargo clippy --workspace --all-targets
cargo deny check          # after a dependency change; `cargo install cargo-deny --locked` once
```

Then commit with a message that says what changed for people, reference the issue (`Closes #n`),
and push. If the user runs the app, reinstall it with `packaging/install.sh` (binaries in
`~/.local/bin`, launcher entry and icons under `~/.local/share`) and restart it.

Packaging: `packaging/install.sh` (per user, no sudo), `packaging/PKGBUILD` (Arch), the launcher
entry `packaging/linux/ai.uds.aischatcraft.desktop` and icons in `packaging/icons/` (the AIS.chat logo
from FWU-DE/ais-chat on a white tile, rendered with `rsvg-convert`).

Releases: add the version's section to `CHANGELOG.md` (`## <version> (<date>)`, German, for
teachers: what changed for them, no internal jargon; the app shows it after the update as „Neu in
Version X“, #153, and `the_running_version_has_a_changelog_section` fails without it), set
`[workspace.package] version` in `Cargo.toml`, commit, push a tag `v<version>`.
`.github/workflows/release.yml` checks that tag against the version and calls the Craft suite's
shared release workflow (`storytold/craft-common-actions`, `release.yml`), which runs our
`packaging/linux/package.sh`, `packaging/linux/flatpak-bundle.sh`, `packaging/macos/package.sh` and
`packaging/windows/package.ps1` and creates a draft release with `SHA256SUMS.txt`. Package names
follow craft-update (`aischatcraft-<version>-<os>-<arch>.<ext>`); `update.rs` finds them with
`pick_asset`. Windows (Azure Trusted Signing or a PFX) and macOS (Developer ID, notarization) are
signed once their secrets are in the repository's `release` environment; the shared workflow signs
Linux packages only on a `release` branch, so tag builds stay unsigned there. "Run workflow" on
Release with dry-run builds the packages and publishes nothing.

Before every release: the Security workflow and CodeQL are green on the commit to be tagged, and
agents have done a full manual security review of the code since the last one (first on 2026-11-25: trust
check, secrets, network, file writes, preview process, workflows), with an issue per finding and
no open finding of high severity.

For now releases have no signatures (owner's decision, 2026-11-25): our workflow always calls the
shared one in dry-run mode (no macOS, no signing, no draft), and its own job `publish` drafts the
release with the suite's `draft-release` action and publishes it on a tag. Since 2026-12-10
(owner's decision) our own job `macos` builds the macOS package on the standard `macos-15` runner:
`packaging/macos/package.sh --arch universal`, ad-hoc signed, not notarized, so the in-app update
on the Mac finds `aischatcraft-<version>-macos-universal.dmg`. A DMG downloaded in the browser
needs "Open Anyway" in System Settings once. Once the certificates are in the `release`
environment, go back to the shared workflow's own macOS job and draft (see the comment in
`release.yml`).

Nightlies: `.github/workflows/nightly.yml` runs daily (and on "Run workflow"). When main has a
commit without a `v*` tag and CI passed on it, it calls `release.yml` with the version
`<next>-nightly.<YYYYMMDD>` (next = Cargo.toml's version, or its next patch once that is
released), which `cargo xtask version set` writes into Cargo.toml and Cargo.lock for the build
only. The pre-release's tag is created when it is published; it is never "latest", so the update
check and the AppImage's zsync link keep pointing at the last stable release. The newest 7
nightlies are kept.
