# Changelog

Notable changes to C-Harness. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- `ch-app`: a desktop window with the inbox groups and an empty state. It follows the system
  light or dark appearance.
- `ch-ui`: light and dark color tokens, status colors, and a WCAG contrast check for text.
- `ch-protocol`: the omp RPC wire layer, ported from ZUS. NDJSON line splitting that skips
  oversized lines without losing the frames around them, `rpc_chunk` reassembly with size
  caps, host error frames, and the pre-flight probe. The probe computes which providers a
  session must run without (`google-antigravity` always, `anthropic` while an OAuth login is
  stored or unknown). It reads omp 18.13.1's answers: the empty-store message on stderr with
  exit 1, and `config get --json` as an object with a `value` list.
- CI on Ubuntu, macOS and Windows: format, clippy, tests, a release build of `ch-app` and
  `ch-runner`, and `cargo deny` (advisories report only).
- `ch-protocol`: the `ch_*` frames the app and `ch-runner` exchange on one NDJSON stream,
  and line routing that passes omp's own frames through untouched. Secrets in these frames are
  hidden from `Debug` output.
- `ch-core`: the session state machine fed by omp events, approval parsing that fails closed,
  risk hints for approval cards, transcript records, and secret redaction ported from ZUS.
- `ch-runner`: starts omp in RPC mode with the model key in its environment only, runs verify
  commands itself, builds the diff, stops the agent, and lands the work as a branch and a
  pull request. It warns when the working tree carries project omp config.
- `ch-runtime`: local sessions in a detached git worktree, and SSH sessions through the system
  `ssh`.
- `ch-vault`: keys and tokens in the OS keychain.
- A release workflow that builds both binaries for Windows, macOS and Linux, plus a static
  Linux `ch-runner`, and drafts a release with `SHA256SUMS`. Releases are not signed yet.
- `SECURITY.md` with the threat model and known limits, `CONTRIBUTING.md`, and issue and pull
  request templates.
- `ch-app`: a bare runner name in Settings means the `ch-runner` beside the app when there is
  one, so a build or an unpacked release runs without editing `PATH` on macOS and Linux.
- `ch-runner`: when omp is not installed, the error says to put `omp` on the `PATH` that
  `ch-runner` sees.
- The C-Harness mark: in the sidebar, on the empty session screen, and as the Windows app
  icon embedded in `c-harness.exe`. `assets/brand` holds the source files and the rules for
  using them.
- `ch-app`: a theme switch in the sidebar with Match system, Light and Dark. The choice is
  saved with the other settings.
- `ch-ui`: a full light palette next to the dark one, with tool group colors and tint chips.
  Tests check text, status and tool contrast in both themes.
- `ch-app`: Lucide icons, and provider logos from lobe-icons in the model chip and Settings.
  Each tool call in the thread shows the icon and color of its group: read, edit, shell, web,
  MCP or agent.
- `ch-app`: the session screen is a thread with the prompt box at the bottom and a review
  panel on the right. The panel holds the changed files, the checks, the land step and the
  session details. When the panel is closed and the agent finishes, the thread asks you to
  review.
- `ch-app`: approval cards carry a shield in the color of their risk.
- `ch-app`: an Approvals choice in Settings, "Ask before edits and commands" (omp's `write`,
  the default) or "Ask before every tool" (`always-ask`). It is sent to omp as
  `--approval-mode` on every start. Full auto is not offered.
- `ch-runtime`: a record of each local session in `c-harness/sessions/<session>.json` under the
  local data folder, with the repository, worktree path, branch, base commit and start time. It
  is written before the worktree is created and deleted after the worktree is removed, so a
  crash still leaves a way back to the work. A session id that still has a record is not
  reused.
- `ch-app`: the empty session screen lists local sessions an earlier run left behind, with
  what is left of each: a live worktree, a worktree whose folder is gone, a record only, a
  record whose repository moved, a worktree with no record, or a damaged record. A record that
  cannot be read at all, such as one another program holds open, is left off the list and
  cannot be discarded. Each row says when its session started. Keep hides one until the next
  start. Discard, pressed twice, deletes its worktree with any uncommitted changes, its
  checkpoint refs and its record, and keeps its `ch/<session>` branch. A double click counts as
  one press, so the warning shows before anything is deleted. Only a folder git lists as that
  session's worktree is deleted; any other is named and left alone.
- `ch-runtime`: an open local session holds `c-harness/sessions/<session>.lock`, so a second
  window cannot start or discard it. The lock is released after the worktree is removed.
- `ch-app`: a usage ledger. Each model turn adds a line to `c-harness/usage/<session>.jsonl`
  with its provider, model, input, output and cache tokens, omp's cost estimate, and whether
  the counts are complete, partial or unavailable. omp's zero means "not reported", so it is
  written as `null`, never as a free turn. The session header sums the turns, and marks a sum
  that misses turns with "≥". If the file cannot be written, the app says so once and tries
  the same lines again after the next turn, when you start a new session, and when you close
  the window or quit. It says so again if the try at a new session fails too. If the try at
  quit fails, those lines are lost, and only a terminal that started the app shows why (a
  Windows release build has none). A write after
  one cut off mid-line, in this run or an earlier one, starts on a new line, and a turn a retry
  wrote twice is read back once.
- `ch-app`: the session header shows how full omp's context window is, as a share of the
  window, read with `get_session_stats` after each turn and after each compaction. Right after
  a compaction omp has no count yet, which is shown as "Context unknown", never as zero. When
  omp ends in the middle of a compaction, the header stops saying it is compacting. From 80%
  the share is drawn in the warning color. A share under one percent reads "<1%".
- `ch-core`: omp's automatic compaction shows as a notice that says whether it finished, was
  stopped, was skipped or failed, and whether omp will retry. A newer compaction notice replaces
  the older one. The transcript keeps the compaction outcome but not omp's summary of the
  conversation, and keeps neither the context questions nor their answers, which name omp's
  session file.
- `ch-app`: Resume on a leftover local session whose worktree is whole. It starts the runner
  again in that worktree and omp on the saved conversation: `--resume=<file>` with the file the
  session record names, or `--continue` when it names none or the file is gone, which may open
  a new conversation. The earlier turns are read back with `get_messages_page` before the
  first prompt is accepted, and the last 200 are shown with a count of the rest. Only prompt
  and reply text comes back, at most 32,000 characters each: a longer prompt keeps its start
  and a longer reply its end. Usage turns number on from the session's ledger. A failed resume
  shows its reason on the row. Resume is offered only while Settings runs sessions on this
  computer. The header takes its title from the earlier conversation's first prompt, or reads
  "Resumed session" when there is none.
- `ch-runtime`: the session record keeps the path of the file omp keeps the conversation in,
  once omp names it in a `get_session_stats` answer. Only an absolute `.jsonl` path with no
  `..` or control characters is kept or passed back, and on Windows only one on a drive
  letter, never a network share. Records without it still load.
- `ch-runner`, `ch-app`: turn checkpoints for local sessions. Each time the agent finishes a run,
  the runner saves the working tree, untracked files included and ignored ones left out, as a
  commit under `refs/c-harness/<session>/turn-<n>`, up to 1000 per session. A failed save is
  not tried again, but the next run is still saved, with those changes in it. The review panel
  lists the last eight, each with how long ago it was saved. Each shows what changed since the
  one before it in a card in the thread, and Restore puts the working tree back as it was then,
  or as the session started. A
  restore first saves the tree it replaces as a checkpoint of its own, so it can be undone. It
  is refused when it would write over or delete a file no checkpoint holds, such as an ignored
  one. Files come back with the repository's line-ending settings. A prompt waits for a restore,
  and up to 15 seconds for the save of the last run. Only a worktree C-Harness made and locked
  for the session keeps checkpoints, so SSH sessions have none. A resumed session lists the
  checkpoints it had.
- `ch-protocol`: `ch_checkpoint`, `ch_restore`, and `from` and `to` on `ch_diff`, answered by
  `ch_checkpoints`, `ch_checkpointed`, `ch_restored` and a `ch_diff_result` that names its range.
- `ch-core`: a failed prompt now says whether trying again can help, read from omp's own error.
  `retryable` makes it transient, a cost cap or HTTP 401, 402 or 403 means a person has to act,
  and anything else is permanent. Failures from the runner or from omp exiting are permanent.
- `ch-app`: while omp retries a model call, the session shows "Retrying 2/3" with omp's error and
  drops the text of the failed attempt. After a failure the banner says "Gave up: <error>" when
  a later try may work, or what to check when a person has to act. The app never retries on its
  own; omp's `retry.maxRetries` setting is the budget.
- `ch-app`: when the model has sent no text, thinking or tool call 90 seconds after a prompt,
  the thread says so and suggests waiting or stopping the agent. omp reports no event for the
  provider connection, so the 90 seconds cover the connection and the first token together.
  After omp's retry delay the wait starts again. It stops while an approval card waits for you
  and starts again from zero once you answer.
- `ch-runner`: each git command of the repository check before omp starts has 30 seconds to
  finish. A check that fails or hangs ends the start with its own `repo` stage, which the
  banner calls "the repository check", so it is never taken for a provider that does not
  answer. A timeout suggests `git fsck`.
- `ch-app`: the session header has a second line that says where the session runs: "local", or
  the SSH host with the port Settings name, then the folder the agent writes in. That folder is
  the session's worktree once the runner has made it, or the checkout on the host. A long path
  drops its middle, so the drive and the session's own folder stay in view.
- `ch-app`: while a session waits for your answer, the OS shows the notification "C-Harness
  needs you". It never names the session or what it asks, because notifications show on the
  lock screen. It goes away once the session stops waiting, closes or the app quits, and
  clicking it brings the window forward. A local session's record notes that it is waiting,
  so after a restart that session is listed first under "Left from earlier sessions", counts
  under Needs you, and says its request expired. Resume starts it again; there is nothing to approve, because omp
  does not ask the old question again. On Windows the app registers the name its
  notifications show under `HKCU\Software\Classes\AppUserModelId\c-harness`. macOS shows no
  notification for a build that is not an app bundle. An SSH session keeps no record, so a
  restart forgets that it was waiting.
- `ch-app`: when the secret scan refuses a land, the Land section lists each finding by file,
  line and kind ("provider token" or "private key"), never the text it matched, and the session
  moves to Needs you. Land anyway lands that exact change. Edit the work and the scan runs
  again. A change too large to scan says so, and Land anyway lands it unscanned.
- `ch-protocol`: `ch_land` takes `acknowledged_tree`, and `ch_error` can carry `secret_scan`:
  the tree that was scanned, up to 50 findings, how many more there were, and whether the
  change was too large to read.
- `ch-app`: a first run in three steps, shown while setup is missing: the engine check, then
  the repository and keys, then the verify command. Settings has "Run setup again". Finish
  stays off, and says why, while step 2 still has something to fix. Skip with setup still
  missing opens Settings instead of a session that cannot start.
- The engine check runs `ch-runner preflight` where sessions run. It reports whether omp is on
  the runner's `PATH` and new enough for `--approval-mode always-ask-cached`, and whether git
  works in the folder. The app checks that the keychain can hold a key by writing and deleting
  a throwaway entry, and that a model key is stored. Each check says pass, fail or not known,
  and every failure has a one-line fix. A runner too old for the check says so and names the
  install command with `--force`. A check still running after 3 minutes, or 5 with the
  model test, is stopped, and the error names the machine where it stalled.
- The model test sends one short prompt with tools off, through omp's print mode with
  `--max-cost` set to $0.05. It runs only when you press its button, which states the cost
  first; a request already sent can still cost more than the cap.
- `ch-runner`: the verify command is guessed from the project files: `Cargo.toml` gives
  `cargo test`, a `package.json` test script gives `npm test`, `pnpm test` or `yarn test` by
  lockfile, `go.mod` gives `go test ./...`, and a `[tool.pytest]` table in `pyproject.toml`
  gives `pytest`. Settings offers what it finds under the verify field. Picking one fills the
  field only while it is empty, and a typed command is never replaced. The app drops any
  suggestion that is not one of these six commands.
- `ch-runner preflight` takes `--workdir` as optional. Without it only omp is checked, which
  is how the engine check runs before a local repository is picked.
- `ch-protocol`: runner protocol 4, with `PreflightReport` and `ModelTestRequest` for
  `ch-runner preflight`. The request's `Debug` output hides the key.
- `ch_diff_result` carries `tree`, the working tree as a git tree, for a diff that ends at the
  working tree. It is written on a private index like the evidence trees, so it can be compared
  with the last check's `tree_after` before Land. The user's index is untouched, and a runner
  older than protocol 4, or one that could not write the tree, sends none.
- `ch-app`: an optional cost cap per session in Settings, in dollars and off by default. It is
  checked when a turn ends, so one long turn can go past it. Once the turns omp priced reach
  it, an abort goes to the running prompt, the session says why, and no new prompt goes out
  until you raise or clear the cap; the line under the prompt says so while the cap alone holds
  it back. Turns omp could not price are not counted, and the header says how many there are.
- `ch-app`: the session header shows the cost as its own item. A session with no priced turn
  reads "Cost unknown", never $0, and turns omp could not price are named beside the sum
  ("$0.12 + 2 unpriced turns"). With a cap set it reads "$1.50 of $5.00 cap", in the warning
  color once the cap is reached.
- `ch-app`: the usage file also keeps omp's own session totals after each turn and a line for
  each passing Verify the app asked for. A check result the app did not ask for is not kept.
- `ch-core`: the usage file read back as totals by token kind and by model, the cost up to each
  session's last passing Verify (averaged over those sessions), and a check of the summed turns
  against omp's totals that names each turn where they differ, without guessing why. `cargo run -p ch-core --example usage_report -- <usage folder>` prints
  the report, or says it was not run when no file holds a turn.
- `ch-core`: a diff keeps the tree it shows, and `Session::current_diff` returns the latest diff
  only when the app asked for it and the agent has not started since it asked. The diff view
  still shows the last one.
- `ch-app`: the Land section opens with a checklist: Checks, Secret scan, Branch and Pull
  request. Each reads pass, fail or unknown with the reason in words, and a screen reader reads
  the same. A passed check reads pass when it ran on the tree the current diff shows. With no
  current diff, a diff on other work, or a runner that sent no tree, it reads unknown and says
  what to do. The secret scan reads unknown until you press Land, because the runner scans
  during the land. The GitHub token is checked when you press Land. Below the list are the pull
  request title and the start of its description. They are not edited in the app; edit them on
  GitHub once the pull request is open.
- `PRIVACY.md` and Settings, What leaves this machine: every place data goes without you
  sending it, with what goes, when, why, whether you can turn it off, and how we know: read in
  code, seen in a test run, seen once by hand, or not verified. Opening a pull request in your
  browser is on it. The list lives in `ch-core` (`outbound`), and a test fails when
  `PRIVACY.md` misses a row of it.
- `ch-runner`: an ignored test, `omp_headers`, runs omp against a listener on 127.0.0.1 with a
  fake key and records the request lines and header names it sends to Anthropic and OpenAI,
  with values only for harmless headers. It fails on a header it does not expect, and when omp
  connects at startup to a host the model-catalogs row does not name, or skips one it names.
  omp gets only the environment variables it needs and is killed if the test fails partway.
  Only rows this test checks are marked "Seen in a test run". `CONTRIBUTING.md` says to run it
  before each release. Checked against omp 18.13.1.
- `ch-app`: a notification when a run ends, so a session is ready for review, while the window
  is in the background. It comes once per run, never for a run you stopped, a land, a crash or
  a start that failed, and says nothing about the work. The next run, a land or closing the
  session takes it down. Settings, Notifications turns it off and can add the system alert
  sound, which is off by default. Both switches save as soon as they are flipped.
- `ch-app`: a question card in the thread when omp asks you something it used to get a cancel
  for: a list to pick from (a `select` that is not a tool approval), a yes or no (`confirm`),
  or a typed answer (`input`, `editor`). Send answer waits for a pick or for words, Skip
  question sends a cancel, and 1 to 9 pick an option while the card has the keyboard. A card
  never takes focus when it appears. A secret input is hidden as it is typed and masked in the
  session record, and the line a card leaves in the thread never repeats typed words. A dialog
  the card cannot read is still cancelled. The gallery shows the card with
  `--gallery-page=question`.
- `ch-app`: the question card answers omp's `ask` dialog: one or several questions, each with
  its own options and omp's pick marked Recommended. A question that takes one answer shows
  radios, one that takes several shows checkboxes, and each has a box for words of your own.
  One Send answers them all, once every one-answer question has a pick or words. Skip and stop
  the run sends the skip, which omp treats as a stop. 1 to 9 pick only on a card that asks one
  question, and never while you type. Typed words go in the session record as a typed answer
  does, with keys and other known secret shapes masked, and the line the card leaves names a
  lone pick and never typed words. omp sends this dialog only to a host that turns it on, so the
  app turns it on (`set_ask_dialog`) once each omp it starts or resumes says it is ready, before
  the first prompt. An omp without that command refuses it and keeps asking one `select` at a
  time, which the card answers as any select. The gallery shows a one-question and a
  two-question ask.

### Changed

- `ch-app`: Copy on a finished reply and on a code block now says Copied for two seconds after
  you press it, as the board's Done state does. A reply's Copy that only shows on hover stays in
  sight while it says Copied.
- `ch-app`: a land the secret scan refused, or a change too large to scan, now says Land anyway
  is in the inspector, where the button is. It used to send you to a review panel that the
  board renamed.
- `ch-app`: every notice is now a callout in plain sentences with no title, as the board writes
  them. An error says what happened, then what to do. A failure a person has to act on, a
  folder C-Harness left in place and settings still missing for a start show the amber warning
  icon; other notes keep the muted one. A notice from the runner no longer shows its raw kind
  as a title. The "Finish Settings first" message is known by its kind, not by its first words,
  so a failure that starts the same way is never taken for it.
- `ch-app`: the sidebar folds to a 48 px rail. The panel button at the right of its header, or
  Ctrl B (⌘ B on macOS), folds it and opens it again, and its edge moves on the smooth spring
  (at once when motion is reduced). The rail keeps every part as an icon or a mark: New session
  as a plus, each session as its mark with the group names as hairlines between them, and
  Settings as the gear, with a dot while setup is unfinished. What no longer shows moves into
  the tooltips: a session's title, state and time, and each button's name and key. Ctrl I
  (⌘ I) opens and closes the inspector while a session is open. `--gallery-page=rows` shows the
  seven states folded.
- `ch-app`: the inspector as the board draws it, 340 px wide with three tabs: Changes, Checks
  and Checkpoints. Changes opens on the totals (`2 files changed`, `+26 −9`), then a card for
  each file with its counts and its hunks under the line each one starts on. Added and removed
  lines sit on the add and delete tints. The app reads the patch itself, so a card stops at 40
  lines, the cards stop at 200 lines and 12 files, an image reads as binary, and a cut patch says
  so under the cards. The Show diff button and the Session details sit at the foot of Changes.
  Checkpoints says when checkpoints are off instead of showing nothing. Land stays under the tabs
  on every tab and takes at most half the panel's height. `--gallery-page=inspector` shows the
  board's change and a cut patch in both themes.
- `ch-app`: the sidebar and the inspector resize. Drag the edge between a panel and the thread,
  or Tab to it and press the arrow keys to move it 10 px at a time; Home and End go to the
  narrowest and widest, and a double-click puts it back. The sidebar takes 200 to 360 px and the
  inspector 280 to 480 px, and the thread always keeps 480 px. Both widths are kept in
  `layout.json` in the app's local data folder and come back at the next start. Below 1100 px of
  window, or when the thread would drop under 480 px, the inspector floats over the right of the
  thread with a shadow instead of taking a column. It slides open and shut on the smooth spring.
  The edge is a 1 px line that firms up under the pointer and while dragged, and turns into a
  2 px accent line with keyboard focus; `--gallery-page=inspector` shows all four looks.
- `ch-app`: the session's top bar as the board draws it. It leads with the session's mark (the
  Working cells while it runs, the ring only while it starts, a plug once the runner is gone),
  then the title and a muted status word such as `Not started`, `Running` or `Disconnected`. A
  failure only a person can clear, such as a land the secret scan refused, reads as `Needs your
  answer`. On the right sit ten meter cells and words for the context (`52% context`, `86%
  context, nearly full`), then what the run has cost, in the signal color once it reaches the cap.
  Stop shows there while Esc would stop the run and reads `Stopping` until the agent has stopped,
  beside Export transcript and Toggle inspector. The repository and branch left the bar for the
  prompt box's tray. Where the session runs, its folder, the token counts and the full context
  reading moved to the inspector's Session section. `--gallery-page=top-bar` shows the bar in
  twelve states.
- `ch-app`: the thread and the prompt box stop at the board's 720 px column. They used to stop
  at 760 px including their side padding, so the column inside was 712 px.
- `ch-app`: the prompt box as the board draws it. One card holds the field, three suggested
  first prompts while a new session has nothing typed, and a bar with the approval mode as cells
  and words (`Ask before edits`), the model, and Send. A tray under the card names the repository
  and branch and the keys that work now. The placeholder says what the box takes: `Describe the
  task`, `The agent is working. Stop it to send something new` during a run, when Stop takes
  Send's place and Esc stops the run, `Answer the request above` while a request waits, and
  `This session has landed. Start a new one to continue`, when the card dims. The model cannot
  be changed during a run; mode and model open Settings, since they apply to new sessions. With
  focus the card shows a stronger border and a deeper shadow instead of a ring. When something
  holds a prompt back and a draft is typed, the tray says why. `--gallery-page=composer` shows
  the board's five states in both themes, with the board's own suggestions and a file attached to
  the draft; attaching a file waits for the core.
- `ch-app`: approvals live in the thread. A card the agent waits on sits at the end of the turn,
  after the trace whose step waits on it, for as long as the runner can take an answer; the dock
  above the prompt box is gone, and the hint under the prompt points to the thread. Once a card
  is answered it leaves a settled line where the reply had got to (`Approved once by you,
  14:02`, local time), and a request omp takes back before an answer leaves `The request was
  withdrawn before you answered` the same way. A line splits a trace as text does and keeps its place as the reply grows. Lines are
  not kept across a resume. `ch-core` counts the withdrawn requests so the screen can tell an
  answered card from a withdrawn one.
- `ch-app`: the approval card as the board draws it. Its title says in plain words what the
  agent wants (`The agent wants to run a shell command`), a chip of cells shows the risk instead
  of the shield, and a line says why when the call is risky, with the policy's reason when omp
  gives one. A shell command sits in a selectable code box that scrolls past 160 px. Approve
  once is the primary answer; at high risk Deny is, and the answer for the whole session is not
  offered. A call the agent offers no way to approve says so and offers only Deny. A tool from
  an MCP server shows its exact name as a chip. No answer takes keyboard focus by itself, so a
  key meant for the prompt box never answers a request. `--gallery-page=approval` shows the
  board's three cards, its proposal for a card that names where the call runs, and the lines an
  answered card will leave in the thread; the withdrawn line carries the dashed chip until the
  core reports withdrawals.
- `ch-app`: a prompt sent while the working tree matched a saved checkpoint gets a checkpoint
  marker above it, with a Restore button that is off while the agent is working. During a
  restore the marker shows a ring and "Restoring checkpoint N"; a restore to the start shows
  that marker at the foot of the thread. Once the tree is back, the core's restore notice is a
  quiet line in the thread instead of a banner. A new session opens on the empty-thread card
  (the large mark at rest and the three marks worth knowing) instead of the logo and intro
  text. The app no longer ships the full-size logo lanes, since nothing in it draws them.
- `ch-core`: the session knows which checkpoint the working tree matches while nothing has
  touched the tree since a save or a restore.
- `ch-app`: the thread cuts each reply where the agent ran its tools and shows each run as a
  trace between the stretches of text. While the turn is on a trace, its header is the
  activity line; once the turn moves on, the trace folds to a row of cells that a click opens
  again. A tool waiting for your approval lights a step in the trace. The tool-calls card under
  the thread is gone. Turns read back from omp after a resume or a restore have no traces yet.
- `ch-app`: one loading ring for every wait (buttons, the setup check, the sidebar, the
  header, review and the tool rows): a faint circle with one turning arc in the color of the text beside it. Rings
  on screen together turn together, and with reduced motion the ring holds still. A developer
  gallery (`--gallery`) shows the ring at each size beside the text it pairs with.
- `ch-ui`: new colors in both themes. The background, surfaces, borders and text are neutral
  grays, and the accent is the text color, so focus and selection no longer use blue. New
  amber, red and green roles back "needs you", errors and diff counts; the status icons keep
  their current colors until the screens move to the new marks. New roles cover the selected row, the composer's focus border, diff line tints and the switch
  track. In the light theme four status colors are a shade darker so they stay readable on a
  hovered row.
- `ch-app`: buttons in three sizes (24, 28 and 32 px tall) with 6 and 8 px corners instead of
  pills, and a medium-weight label. Each tone's fill moves one step on hover and one more on press;
  a danger button is a plain button with a red label. Keyboard focus draws a 2 px ring in the
  accent, 2 px outside the edge. Notices are now callouts on the surface color with an info or
  warning icon, instead of a colored stripe down the left side. The developer gallery's
  `--gallery-page=buttons` shows every tone in every state, the sizes and the callouts.
- `ch-app`: a running session's row in the sidebar shows the nine-cell mark at work (one cell
  going round the edge of a 3 by 3 grid) instead of the loading ring, which now stays for plain
  loading. With reduced motion the mark rests as a still comet. The developer gallery's
  `--gallery-page=cells` shows every nine-cell state in every size.
- `ch-app`: the nine-cell Waiting mark sweeps its middle row and the Writing mark types its
  rows, each on its own cycle; with reduced motion they rest as a dash and as two lines. The
  same cells now come in rows: ten for the context meter, which turns amber from 80%, three for
  a risk level, and one per step of a trace, with a running step that blinks. The gallery's
  cells page shows the stills and these rows.
- `ch-app`: a button whose action is running keeps its width and its tone: Land and open PR
  shows the ring and "Landing" in the same space, and Discard for good stays red while it
  shows "Discarding". It takes no clicks until the action ends.
- `ch-app`: a segmented control. The picked choice sits on a raised thumb that slides to the
  next pick with a small overshoot, or jumps there with reduced motion. The left and right arrow
  keys move the pick and wrap at both ends, and keyboard focus rings the thumb. `ch-ui` gains
  the shadow tokens for the thumb and for raised surfaces in both themes. The developer
  gallery's `--gallery-page=states` holds the control in every state and has one in each theme
  to try. The theme switch in Settings uses it.
- `ch-app`: a prompt chip, the one chip that can be pressed: a hairline box taller than a label
  chip, with muted words that brighten under the pointer. While its prompt loads it shows the
  ring before the words. A status chip shows a session's state as its nine-cell mark and one
  word; Starting and Running take the ring. Only Needs you (amber) and Failed (red) color their
  word, and Landed stays neutral. The gallery's states page now names
  each state under the control, as the board does, and adds the plain button, the prompt chip,
  the seven status chips and the composer's three prompt chips to try. No screen uses them yet.
- `ch-app`: the design board's sixteen icons (check, close, chevrons, plus, terminal, edit,
  settings, sidebar, stop, send, copy, undo, info, warning and branch) replace the Lucide icon
  for each of those concepts. They are drawn for C-Harness on a 16 px grid and are under the
  project's own license; the Lucide icons stay for what the board does not draw. The sidebar
  header's mark is the board's small mark: three open arcs in the text, muted and faint colors
  instead of the brand colors. Callouts can now be written as plain sentences without a title.
  New small parts: a key cap, a skeleton for the session list at start-up, a dashed chip for
  what the session model cannot report yet, and a Copy button that says `Copied` for two
  seconds. No screen uses the new parts yet.
- `ch-app`: the developer gallery has two more pages. `--gallery-page=parts` shows the
  skeleton, key caps, chips, context meters, the three callouts, the board's icons and the small
  mark. `--gallery-page=colors` shows the neutral ramp, the three hues, a table of where each
  role may and may not appear, and the seven session states in one line with the context
  warning. The cells page now opens with the board's alphabet of states, and the button page
  shows the Copy button held on `Copied`, at rest, and live.
- `ch-ui`: tests hold the board's contrast targets on every ground in both themes (text 7:1,
  muted and faint text 4.5:1) and that a closer surface is never darker than the one behind it.
- `ch-app`: a nine-cell mark that is given a new state changes to it cell by cell, from the top
  left to the bottom right: each cell fades for 70 ms, 20 ms after the one before, so the whole
  change takes 230 ms. It starts from the cells as they were last drawn, so a change that comes
  part way through another, or while the mark moves, does not jump. A mark shows its first state
  at once, and with reduced motion every change is instant. The gallery's cells page shows one
  48 px mark going through the states every 1.8 seconds; with reduced motion it stays on Idle.
- `ch-app`: a session row as the board draws it: the state's mark, a title, a faint second line
  and a time in figures of equal width, 44 px tall with the second line and 32 px without. A
  running session's row shows the moving Working cells; the ring stays for a session that is
  starting, and on the status chip. Hover is a flat fill that comes at once. The selected row is
  marked by one neutral band behind the list that glides to the row picked in 180 ms, or jumps
  there with reduced motion, and its second line turns muted so it still reads on the band.
  Keyboard focus is a 2 px ring inside the row's edge; Enter and Space pick the row. The
  gallery's `--gallery-page=rows` shows the board's ten row specimens and a list to click. The
  sidebar lists its sessions with these rows.
- `ch-app`: the theme switch moved from the bottom of the sidebar to a new Appearance section in
  Settings, as a segmented control with the words Match system, Light and Dark instead of three
  icons. A pick applies and saves at once, without Save, as before.
- `ch-app`: the sidebar is laid out as the board draws it, 248 px wide. The app's name heads it,
  then a full-width New session button, then the sessions under the groups Needs you, Running,
  Ready for review and Earlier, each with its count; a group with no session is left out. The
  open session and the sessions an earlier run left waiting on you are both listed, each row
  with its repository and state on the second line and its age at the end. A failed run and a
  runner that went away both sit under Needs you. An idle session
  now rests under Earlier instead of Needs you. While the folder is still searched for sessions
  an earlier run left, a skeleton stands under the list. Settings sits at the foot, with Finish
  setup beside it until setup is done. The old Inbox counts are gone; the groups say the same.
- `ch-app`: the thread's lines as the board draws them, in the developer gallery for now. A tool
  row is 28 px tall: the tool's icon in the faint color, or the ring while it runs, a sentence
  that says what the tool did (`Ran a shell command`, `Searched the files`), and at the end its
  time, `Done`, or the failure in red. An open row unfolds its output below in code type, and a
  line too wide for the thread scrolls across. A checkpoint marker is one faint line above its
  prompt: a notch, `Checkpoint 2 before this prompt`, a hairline and a small Restore button;
  while it restores the ring takes the notch's place and the button goes. The line at the foot
  of a turn in flight shows the nine-cell mark for what the turn is doing, a sentence and the
  time so far; an approval holds all nine cells amber and still. A new session opens on a card
  with the large mark at rest, `Describe the task to start`, and the three marks worth knowing.
  `--gallery-page=lines` and `--gallery-page=activity` show each specimen; the ones that need
  the core to name the command or report thinking carry the dashed chip. With reduced motion
  the rings in these lines hold still.
- `ch-app`: a turn's tool calls as one trace, in the developer gallery for now. Its header reads
  as the turn's activity line: the nine-cell mark, what the turn is doing or did, a chevron and
  the time. Folded, the steps lie down beside the words as one cell each, a failed step red and
  the running one blinking. Open, a tape of small cells runs down from the mark through every
  step and lights each step's cell in its tone: muted when done, blinking while it runs, amber
  when it waits on you, red when it failed. The tape stops at the last step, so where it ends is
  where the turn stands. A Thought step unfolds what the agent thought in faint text beside the
  tape. A settled header counts what the calls did (`Read 4 files, searched twice`) and, past
  two kinds of work, counts the calls (`3 tool calls`). An edit step can show the lines it
  added and removed. `--gallery-page=traces` shows the board's ten traces; the ones that need
  the core to name a file or a command carry the dashed chip.
- `ch-app`: the agent's reply cut into prose and code blocks, in the developer gallery for now.
  Prose is selectable Markdown in the thread's type, with inline code in a small surface box
  and lists indented as the board draws them. A fenced code block is a block from its first
  line: a header names its language or file and holds Copy, which waits for the closing fence,
  and long lines scroll sideways instead of wrapping. While the reply arrives, the activity line
  says `Writing` and no cursor glyph sits in the text; a finished reply shows Copy on hover or
  focus; a stopped one keeps its text and says so; one that failed mid-reply says what happened,
  what is kept and what to do. Links open only when they go to the web and hold nothing a URL
  never holds raw, such as a space or a quote; images are never fetched and raw HTML shows as
  text. `--gallery-page=reply` shows the board's five reply
  blocks and a prompt with its finished reply.
- `ch-app`: the session's thread draws each prompt in the board's bubble and each reply as
  prose and code blocks. The turn in flight ends with the nine-cell activity line saying what
  the agent is doing: waiting for your answer, retrying (with omp's count and the first line of
  its reason), waiting for the first reply and then saying when that runs late, running a tool,
  writing, or working. Lines worth timing show the time so far, and the clock starts again when
  the thing it waits on changes. A turn you stopped keeps its text and says so; a turn whose
  agent exited, or whose runner went away, mid-reply shows the failure ending. The separate
  retry and late-first-reply banners are gone, since the activity line carries both. Earlier
  turns show as finished replies, and a turn that settled with no text says `No reply.`
- `ch-app`: Ctrl N starts a new session and Ctrl , opens Settings (⌘ N and ⌘ , on macOS), and
  the sidebar prints both keys beside what they do. Ctrl N does nothing while the agent is at
  work, as the button is off then. New session's tooltip says what ending the open session
  keeps, and a session that waits says it resumes once the open one ends.
- `ch-app`: Land is off while a checklist item blocks it: the last check failed or timed out,
  the work changed while the check ran, the runner never recorded which work it checked, the
  runner is too old to scan, the branch name is one git refuses or is the base branch, or the
  Landing settings are not finished. A session where no check has run still lands, and its pull
  request says so. A refused secret scan still leaves Land anyway. Once the runner has refused a
  land, for secrets or anything else, a bad check no longer blocks the next try, since checks
  only run in review; the pull request says what the check found. While the agent still works,
  the section says Land waits for review.
- `ch-app`: when a run ends, the app asks the runner for a diff of the whole session, so the
  Checks row can match the last check without pressing Show diff. The runner refuses a land
  while a diff runs, so a land waits for any open diff. Once the agent has stopped, it waits up
  to 15 seconds and then goes out; if the diff is still running, the runner refuses it. Restore
  stays off until the diff comes back. A diff with no answer after two minutes is noted once in
  the log; it stays open, so an answer that comes late is still shown.
- `ch-app`: the header shows the share of input read from the cache (`99% cached`) instead
  of the cached token count. When some turns went uncounted, the share is of the counted ones
  and marked `~`.
- `ch-runtime`: local worktrees are created locked, with the reason
  `c-harness session <session>`, at the commit their record names. `git worktree prune` no
  longer drops a session whose folder went missing; removing the session still does. Local
  sessions need git 2.33 or newer.
- `ch-runtime`: a session id is claimed by creating its record with create-new, so two starts
  of one id cannot both win.
- `ch-runtime`: ssh gives up on a host that does not answer within 15 seconds
  (`ConnectTimeout=15`), for sessions and the setup check alike.
- `ch-app`: New session moved to the sidebar. It waits until the agent is stopped, and a land
  in flight keeps the session open unless the runner is gone.
- The session screen calls the coding agent "the agent". Settings, install help and error
  messages still name omp, because that is the program you install and configure.
- `ch-core`: once omp has ended, a line the runner could not pass to it is a warning, not a
  failure, so it no longer replaces why omp ended or fails a session that was stopped.
- `ch-app`: the context window is also read when omp says it is ready, so a session learns
  where omp keeps its conversation before the first turn. An answer without a count, before
  any count, leaves the meter blank. The transcript keeps neither history page requests nor
  their answers.
- `ch-core`: a warning the session already shows is not added again, so a checkpoint save that
  fails the same way after every run shows one warning.
- `ch-app`: a run that ends with no reply text and no tool calls saves no checkpoint, and the
  thread says so under the run. Any edit you made in the worktree meanwhile goes into the next
  checkpoint.
- `ch-app`: the header names an SSH session after the folder of its remote checkout instead of
  the host, which moved to the new line. A session keeps the host and folder it started with
  when you change Settings.
- `ch-app`: Restore moves the agent's conversation back to the same checkpoint as the code, so
  the agent no longer sees turns from after it. After each saved run, the app labels omp's
  conversation at that point (`c-harness:turn:<n>`), and the next prompt waits for the label as
  it waits for the save. A restore moves the conversation first, then the code. If the runner
  refuses the code, or omp takes more than 15 seconds to move, the conversation is moved back.
  An omp that answers `set_label` or `navigate_tree` as an unknown command cannot label or move
  the conversation, so a restore is refused there with that reason, as it is for a checkpoint
  that has no label. omp 18.13.2 is the first release expected to know both. When
  that move back fails or runs late, the app reads where the conversation is and tries again
  about once a second, for up to 15 seconds, before it reports a conversation left at the
  checkpoint. After a restore the thread is read again from omp, so it shows the same turns a
  resume would, a new prompt waits for that read, and the transcript goes back to its end. Usage
  and cost are not rewound, and no model call is made. If the app closes between the code restore
  and omp saving the move, the two can disagree after a resume; nothing detects that yet.
- `ch-core`: the transcript does not keep omp's `get_entries` requests or their answers.
- `ch-app`: a session with an open question sits in Needs you, as one waiting on an approval
  does, and the sidebar line under it now says "waiting for you" instead of "waiting for
  approval".
- `ch-app`: omp runs in `--mode rpc-ui`, its RPC mode with the tool UI on, so a tool such as
  `ask` can ask you something through the question card, not only an extension. Tool approvals
  come as before. omp's docs say bash commands still run without a pseudo-terminal, as under
  `rpc`; that was not checked against a running omp. The notices a tool can now send
  (`notify`, `setStatus`, `setWidget`, `set_editor_text`) take no answer and are not shown yet.
- `ch-core`: the transcript keeps the `set_ask_dialog` request beside omp's answer, so a record
  says whether `ask` came as one dialog or as one select per question.

### Fixed

- `ch-app`: omp's `form` dialog is cancelled at once, so an extension that sends one cannot
  leave the run waiting for an answer the app has no screen for.

- `ch-app`: the app opens again. Its shortcuts (`secondary-n`, `secondary-,`, `secondary-b`,
  `secondary-i`) are now read against the OS it runs on, where `secondary` is command on macOS
  and control elsewhere; read without one they stopped the app with a panic before its first
  window, the gallery included. A shortcut that cannot be bound is reported on stderr and left
  out instead.
- `ch-app`: a panel edge pushed against the window's cap, by a drag or a key, keeps the wider
  width you chose instead of saving the capped one, so the inspector comes back to that width
  once the window is wide enough again. A drag whose release never reached the handle is saved
  when the next drag starts or when the app quits, and a run with no config folder says on stderr
  that panel widths are not kept.
- `ch-app`: buttons on a card, a callout, the inspector or a code block now leave their focus
  ring's gap in that fill instead of the window's. In both themes the gap showed as a band of
  the wrong colour between the button and its ring, and a button with no fill of its own, such
  as a callout's Dismiss or a code block's Copy, took the window's colour across its whole face
  while focused. This covers the checkpoints and land buttons, the review prompt, the landed
  card's Open pull request, the first-run cards and the leftovers rows.
- `ch-app`: a suggested prompt's focus ring in the composer now leaves its gap in the card's
  colour. In the dark theme the chip, which has no fill at rest, showed the darker window
  colour across its face and in the gap while focused.
- `ch-app`: the transcript follows new output only while you are at the end. Scrolling up stops
  the follow and shows Jump to latest at once, whether or not anything new has arrived below, so
  an approval card that comes in while you read is one click away. Jump, End or scrolling back
  to the end follows again; new output never does. Output that grows or is trimmed above
  where you are reading no longer moves what you are reading, and a long reply keeps its start,
  to within a block, while you read it, until the part shown reaches about 40,000 characters;
  then it jumps to the newest part again.
  Sending a prompt follows the end again.
- `ch-app`: a diff asked for in review that arrives after you sent a prompt and the agent
  settled no longer counts as current, so the Checks row can't read pass on work that changed
  after the diff was asked for.
- `ch-app`: each way a restore can fail says what it left behind. A runner that refuses before
  it changes anything leaves code and conversation as they were. A runner that stops partway
  says the code may be partly changed and names the checkpoint that holds the tree as it was
  before the restore; that checkpoint can be restored like any other. If omp stops during a
  restore, the note says both were left unchanged, or, once the code is back, that the
  conversation's move may not have been saved. When omp does not save the move, the thread is
  read again so it shows the conversation as the agent sees it.
- `ch-app`: Restore is off while omp is stopped. Diff, verify and land still work.
- `ch-app`: a stop the runner could not carry out no longer leaves a land waiting behind it.
  The runner refuses any later stop or land after that, so the land is dropped and the log
  says so. A stop the runner refuses before it reaches omp drops the land too, and omp can be
  stopped again.
- `ch-app`: a land held for a diff that can no longer be sent, because the runner has gone, is
  noted in the log instead of vanishing.
- `ch-app`: a checkpoint that can't be marked in the conversation says why, including when omp
  does not answer or the run left nothing to mark. An omp that lacks the label command is told
  once, and later runs no longer read its conversation for a mark it can't make.
- `ch-app`: a code restore that takes over two minutes is noted once. Prompts, review and land
  keep waiting for the runner's answer, since only that says what the working tree holds.
- `ch-app`: with no current diff, the Checks row names the button to press, Show diff or
  Refresh diff under Changes, instead of asking for "a fresh diff".
- `ch-app`: saving Settings no longer clears a banner about the session, such as a stop at the
  cost cap. The "Finish Settings first" banner lists what is still missing and goes away once
  nothing is.
- What leaves this machine: the row for commands the agent runs no longer says your approval
  mode can let them run without asking, since both Approvals choices ask before each command.
  What can is approving a tool for the session, and the row now says so.
- What leaves this machine: the note under the list no longer says the header test runs before
  each release. Someone starts it by hand, and no automated build runs it.
- `ch-runtime`: a setup check that runs out of time now ends the omp and git it started too,
  not only the runner. If those can't be signalled, the runner itself is still ended. On a
  machine reached over SSH it still ends only the local `ssh`.
- `ch-runner`: stopping a step that runs too long also ends children that moved to a process
  group of their own on macOS and Linux. The code that does this now lives in `ch-proc`, which
  `ch-runtime` shares.
- `ch-runner`: when omp exits but the processes it started could not be ended, the stop is
  reported as failed, and land and restore stay refused, since those processes may still change
  the working tree. Before, it read as a clean stop.
- `ch-proc`: on macOS and Linux, the last kill no longer names the root's pid once the root has
  exited, since another process may have taken that pid. Its process group is still ended.

### Security

- `ch-runner` pins git to the session's own repository and working tree, and refuses a working
  directory nested inside another repository.
- The GitHub token is only ever sent to `https://github.com/`: a land that carries a token is
  refused for any other remote. UNC paths are refused as remotes.
- Land is refused while a verify, diff or restore is still running. A restore is refused while
  any of them runs, or while a checkpoint is still being saved.
- Checkpoints are kept only in a worktree locked for the session, so a restore never rewrites a
  checkout C-Harness did not make. The agent can rewrite these refs, so they are never used as
  evidence. They are deleted with the worktree, and land pushes only the session branch. A
  restore or a diff reads a checkpoint ref only when it points at a commit with C-Harness's
  checkpoint subject, never a tag or another commit, and a restore that changes more paths than
  it can check (16 MiB of names) is refused.
- `ch-runtime` runs git with hooks and `fsmonitor` turned off, as `ch-runner` already did, so
  creating or removing a worktree, or deleting its checkpoints, runs no program the repository
  names. It also drops `GIT_ALTERNATE_OBJECT_DIRECTORIES` from git's environment, like the
  other variables that point git at another repository.
- Dialogs the app cannot answer (`form`, and any the question card cannot read) are cancelled.
  omp reads that as a refusal, and for an `ask` it stops the run.
- A question from omp's `ask` tool is never drawn as a tool approval, even when the model titles
  it `Allow tool:` and labels its options like one. omp ends every `ask` question it sends as a
  `select` with an `Other (type your own)` row that the model cannot write, and a `select` with
  that row now always opens the question card.
- `ch-app`: the session itself refuses a land while the agent works or waits on you, not only
  the Land button. Tests pin down that no button grants anything on its own: an answer goes
  out only for an approval omp still holds open, once, and with a choice omp offered.
- A runner frame that arrives inside omp's `rpc_chunk` sequence is dropped, so omp cannot forge
  verify evidence, a diff, a stop or a landed branch.
- `ch-app` drops a runner reply that names no open request of its kind: evidence must answer a
  verify the app sent, a diff a diff, a stop a stop and a landed branch a land, each only once.
  Dropped replies are logged and kept out of the session.
- omp no longer starts in its own default approval mode, full auto: the app always sends
  `--approval-mode`, and a repository's `.omp` config cannot change it. `ch-runner` refuses
  `--yolo`, `--auto-approve` and an approval mode omp does not know, which omp would silently
  replace with full auto. It also refuses a start without `--approval-mode` or with it twice,
  and accepts `always-ask-cached` only from an omp whose `--version` reads 18.12.3 or newer.
  Settings does not offer that mode.
- The host overlay turns omp's memory off (`memory.backend: "off"`), so omp keeps nothing of
  its own between sessions.
- The host overlay pins omp's `ask.timeout` to 0, so a question from the agent waits for you.
  With a timeout set in your own omp config, omp would pick the recommended answer after that
  many seconds, and deny an approval nobody answered.
- Verify evidence names the work it ran on: `ch-runner` writes the working tree as a git tree
  (on a private index) when the command starts and when it ends, and sends both as
  `tree_before` and `tree_after`. Land is refused, with the reason, when the work changed while
  that check ran or after it, so a file edited after a passing check cannot land on its
  evidence. `ch-app` refuses Verify while the agent is working. The pull request marks a check
  that ran on earlier work as "(on earlier work)".
- `ch-runner` scans a land for secrets before it commits or pushes anything. It reads every
  line the change adds over the commit the session started from, and refuses the land when a
  line holds a PEM private key header or a token with a known provider prefix and a digit. The
  refusal names the file, line and kind, never the value. Files git treats as binary are not
  scanned. A diff over 32 MiB is refused as too large to scan, never scanned in part. A land
  that sends `acknowledged_tree` skips the scan only when that tree is the one the runner
  computes again, so any edit after the person looked is scanned. The scan is a floor: a key
  with no known prefix, or a PGP key block, passes.
- `ch-app` lands only through a `ch-runner` whose hello announces protocol 3 or later, the first
  that scans a land for secrets. `RUNNER_PROTOCOL_VERSION` is now 3. With an older runner, or
  one that never said hello, the Land button is off and the Land section says why and to
  reinstall `ch-runner` with `--force`.
