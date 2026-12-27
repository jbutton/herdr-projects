# Changelog

What this copy changed since [upstream's v1.2.27](https://github.com/eliasstravik/shepherdr/releases/tag/v1.2.27), the
last 1.x release of herdr-projects. Oldest first. The first eight came without a pull request, the rest through one
each. This copy makes no version tags yet, so the list is one section.

## Since v1.2.27

- A task's review covers only its own work: the range starts at the newer of main as merged in and the task's start, so
  a sync against a checkout that was behind no longer pulls old main history into it.
  ([1101d71a](https://github.com/jbutton/herdr-projects/commit/1101d71a))
- Two fixes to 1.2.27's own changes: an outside CI's passing check no longer hides another CI's failing check of the
  same name, and autopilot no longer takes a turn typed straight into the terminal for its own.
  ([e33c42c3](https://github.com/jbutton/herdr-projects/commit/e33c42c3),
  [4e02936a](https://github.com/jbutton/herdr-projects/commit/4e02936a))
- On macOS a process the board ended counts as ended (zombies were told only from `/proc`), and the clean-up names the
  folder a leftover process runs in. ([8381e6f2](https://github.com/jbutton/herdr-projects/commit/8381e6f2))
- The check passes on macOS from a task's long temporary folder: each test's socket is in a short `/tmp/swt-…` folder,
  under macOS's 104-byte limit, and a flaky clock test stands still.
  ([7d34070c](https://github.com/jbutton/herdr-projects/commit/7d34070c))
- `stop` and the clean-up find a task's processes on macOS (from the system, where Linux reads `/proc`), and never end
  a run of the board's own program. ([2e599ea0](https://github.com/jbutton/herdr-projects/commit/2e599ea0))
- `merge.syncRemote` (off by default): a task that lands in your checkout keeps up with that branch as origin has it,
  not with a checkout that may be behind, and your checkout is fast-forwarded to it before the work lands.
  ([8313210d](https://github.com/jbutton/herdr-projects/commit/8313210d))
- `merge.by none`, for a repo whose work lands through code review on GitHub: a task whose review passed waits as
  `Review passed: ready for code review`, and the board never merges it.
  ([4b561cb5](https://github.com/jbutton/herdr-projects/commit/4b561cb5))
- Every `gh` call names origin's repo, so in a fork's checkout with an `upstream` remote the board never reads
  upstream's pull request of the same number.
  ([6e32aa4a](https://github.com/jbutton/herdr-projects/commit/6e32aa4a))
- A task starts from origin's base branch fetched at that moment (the whole start held to 10 seconds), not from a copy
  up to a day old. ([#2](https://github.com/jbutton/herdr-projects/pull/2))
- The push of a task's branch leases the exact commit origin has and never pushes over commits the task lacks, skips a
  head origin already has (so its pre-push hook does not run for nothing), and runs with the worktree's `mise` tools.
  ([#4](https://github.com/jbutton/herdr-projects/pull/4))
- Each GitHub check is judged by its newest run, so an older run that was cancelled or failed no longer fails or holds
  up a pull request. ([#7](https://github.com/jbutton/herdr-projects/pull/7))
- A done task's clean worktree is removed also when it has submodules, nested ones included, and is looked at again
  right before it goes. ([#8](https://github.com/jbutton/herdr-projects/pull/8))
- `archive.doneAfter` (off by default): a task done for that long archives itself; pinned tasks stay.
  ([#9](https://github.com/jbutton/herdr-projects/pull/9))
- A Codex reviewer starts with its hooks off and is never started signed out; a Codex on a provider of your own that
  needs no sign-in still reviews. ([#3](https://github.com/jbutton/herdr-projects/pull/3))
- A Codex transcript is found in the day folder its id names, not by listing all of `~/.codex/sessions`.
  ([#10](https://github.com/jbutton/herdr-projects/pull/10))
- An agent that went away or exited mid-task is started again in its own conversation, three tries at most, before the
  task waits for you. ([#1](https://github.com/jbutton/herdr-projects/pull/1))
- An MCP server that a helper such as `uv tool run` starts with its input on `/dev/null` counts as the agent's: it no
  longer keeps a done task's space in use, and `stop` leaves it running.
  ([#12](https://github.com/jbutton/herdr-projects/pull/12))
- A task that stops without a summary shows the agent's last words, not Claude Code's footer or its notices over the
  input box. ([#6](https://github.com/jbutton/herdr-projects/pull/6))
- `review.prComment` (on by default): turned off, the review posts no comment on the pull request; it still runs and is
  judged at the gate. ([#13](https://github.com/jbutton/herdr-projects/pull/13))
- A merge into your checkout (no pull request) is a fast-forward that git guards: a stray file no longer blocks it, an
  ignored file it would overwrite stops it, and a repo that signs its commits gets a signed merge commit.
  ([#14](https://github.com/jbutton/herdr-projects/pull/14))
- The keeper rereads a working task's transcript only when it changed, and then only the added bytes.
  ([#11](https://github.com/jbutton/herdr-projects/pull/11))
- A `stalled` task event for automations and autopilot: a task whose agent works but shows nothing new for
  `stall.after`, or runs well past its estimate, fires it once per stall.
  ([#5](https://github.com/jbutton/herdr-projects/pull/5))
- A command Claude Code runs in the background counts as running work until it ends, so the task is not finished
  under it. ([#16](https://github.com/jbutton/herdr-projects/pull/16))
- `usage.extra` (`allow`, `ask` or `defer`): the board reads each agent's usage windows with no model call, says when
  one works on paid extra usage, and can stop to ask or wait for the window to reset.
  ([#18](https://github.com/jbutton/herdr-projects/pull/18))
- The TLS crates behind the voice call no longer accept certificates through distrusted emSign intermediates
  (rustls-webpki 0.103.17, webpki-roots 1.0.12), and the other crates are at their newest compatible versions.
  ([#19](https://github.com/jbutton/herdr-projects/pull/19),
  [#24](https://github.com/jbutton/herdr-projects/pull/24))
- Claude takes `claude-fable-5-2`: a setting that names it is no longer refused.
  ([#20](https://github.com/jbutton/herdr-projects/pull/20))
- `bin/run.sh` and `herdr-projects update` look for releases in this repo only: upstream's program is never downloaded,
  and a build older than its source runs with a line saying so.
  ([#21](https://github.com/jbutton/herdr-projects/pull/21))
- The board never types into a pane whose agent's program has ended: a task's text no longer goes into the shell left
  behind (where it ran as commands). Under `usage.extra defer`, a start whose usage window ends it waits for that window
  and carries on by itself at the reset, instead of "Not started", and a window known to be used up holds the start back.
  ([#30](https://github.com/jbutton/herdr-projects/pull/30))
- A question the coordinator needs you to answer is the first line of its message, a `decision` tag and the question in
  bold, so a long answer no longer hides it.
  ([#31](https://github.com/jbutton/herdr-projects/pull/31))
- Under `usage.extra defer` a review no longer runs on extra usage: while its reviewer's program is on it, the next on
  `reviewer.fallback` with room reviews, else the task waits as `Reviewing: waiting for the usage window: resets 17:00`
  and is reviewed by itself then (under `ask` it waits for you). A task waiting for a usage window carries on as soon as
  a fresh reading shows room in both windows, so a reset bought early is no longer waited out.
  ([#32](https://github.com/jbutton/herdr-projects/pull/32))
- `run.window` holds tasks until a quiet time window of this machine, such as `nights`, `weekends` or
  `mon-fri 22:00-06:00, weekends`: a task delegated outside it waits as `waiting for its window: starts 22:00`, holding
  no slot, and starts by itself when it opens (late after a sleep, its row says so); `delegate --now` starts it anyway.
  `run.windowEnd pause` lets a task still working when its window closes end the step under way and carry on by itself
  in the next window. ([#33](https://github.com/jbutton/herdr-projects/pull/33))
- `usage.extra.claude` and `usage.extra.codex`: extra usage can be allowed for one program and not the other (Codex
  reviews on its credits while a Claude Code agent waits for its window). A program's own, said anywhere of yours,
  comes before any `usage.extra`, and `show`, `show <id>` and `details <id>` say which counted and where.
  ([#34](https://github.com/jbutton/herdr-projects/pull/34))
- A stop holds the whole agent: a Claude Code agent whose background helpers still work a minute after `stop` or a stop
  for extra usage has its program ended, and a helper that wakes a stopped agent no longer carries the task on, reviews
  it or gives it leave for extra usage. `retry` carries on a task you stopped; after a stop for extra usage the agent
  is told the board stopped it, not you.
  ([#39](https://github.com/jbutton/herdr-projects/pull/39))
- `board.notify` no longer says a task waiting for approval needs you the moment main cannot be fetched (a machine
  that woke before its network or its SSH agent did), nor that the same work is ready to approve again once it is: only
  5 failed tries in a row are news. Each wake used to bring a second "ready to approve" for nothing new.
  ([#36](https://github.com/jbutton/herdr-projects/pull/36))
- `herdr-projects usage [claude|codex] [--days N]`: when each program's usage window changed, as the board read it,
  and where its agents' extra usage began and ended. Kept from now on in `usage-log.jsonl` beside `usage.json`, which
  holds only the newest reading.
  ([#37](https://github.com/jbutton/herdr-projects/pull/37))
- The Coordinator follows Claude Code's `continued-in` records: a chat Claude Code carried on in a new session is
  resumed in that one, and one Herdr brought back after a restart in the old session is started again on the newest
  once it is at rest. It no longer comes back without its latest conversation.
  ([#38](https://github.com/jbutton/herdr-projects/pull/38))
- The Coordinator is no longer restarted while its program still works in the newest session of its chat: the board
  closes its tab for the newest session only when its program has exited, or when that session has been still for a
  few minutes and the program is in another one. A conversation Claude Code kept running in its background is taken
  back by itself: the board waits until it is still, runs `claude stop` and resumes it in the Coordinator's tab, or
  names the two commands to run.
  ([#40](https://github.com/jbutton/herdr-projects/pull/40))
- A coordinator on autopilot wakes with `has a question` for every task it added, also one it added while you chatted
  with it (a research task always ends so), and again when an agent that went to work after its question (as after a
  usage limit's reset) ends a turn still asking it. Such a task stays yours: autopilot may read it, never answer,
  retry or approve it.
  ([#41](https://github.com/jbutton/herdr-projects/pull/41))
- A coordinator on autopilot also wakes when a board review ends in a way it cannot settle by itself: a review that
  timed out or ended with another error (`HSW-84 review timed out`), and one that passed while autopilot may not say
  yes, as under `merge.by none` (`HSW-84 passed review, waits for your word`). For its own tasks and for those it
  added while you chatted with it, where it is news for you and gives it no rights; each review wakes it once.
  ([#49](https://github.com/jbutton/herdr-projects/pull/49))
- The reviewer, of the work and of a plan, now reads what you or a coordinator told the task after its description
  (`tell`, the board's chat) as later instructions that win over the description, so a task whose scope you narrowed
  is no longer failed for what it was told to leave out.
  ([#42](https://github.com/jbutton/herdr-projects/pull/42))
- A Claude worker that ends its turn while a Monitor still watches (CI, a long test run) is no longer taken for
  finished: the check and the review wait until the Monitor's command ends, it expires, it is stopped or its own
  timeout passes. Its events end nothing. (From upstream Shepherdr #694 and #1389.)
  ([#44](https://github.com/jbutton/herdr-projects/pull/44))
- A Claude reviewer, and the attempts' picker on Claude, start without your own MCP servers (`--strict-mcp-config`):
  they only read, and the servers' tool lists could fill the reviewer's context before it read a file. The working
  agent keeps them. (From upstream Shepherdr #1269.)
  ([#45](https://github.com/jbutton/herdr-projects/pull/45))
- A decision the coordinator needs from you now starts with a red circle (``🔴 `decision` **Post the 5 replies?**``),
  red in its own pane whatever the terminal's theme. In the board's chat the word `decision` is red and bold in every
  theme, with the circle or without, and the coordinator's row shows `?` for it even when the message goes on after
  the question. ([#47](https://github.com/jbutton/herdr-projects/pull/47))
- Autopilot no longer types a wake over words you left unsent in a coordinator's box: the wake waits until the box is
  empty (the program's own faint suggestion there does not count). A wake that still went in glued to words you typed
  in that instant is your message, not a wake, so nothing you asked for in it is refused as autopilot's, and the wake's
  reasons wait for the next one. ([#48](https://github.com/jbutton/herdr-projects/pull/48))
- The pull request the board opens and the commits it writes no longer name the task (the `Task: HSW-134
  (herdr-projects/134)` line is gone): the pull request's body is the agent's closing note with its `Closes #N` lines,
  and a commit says the task's title. The agent's rules now say its closing note becomes that pull request's
  description, so it is written for the repo's reviewers and never mentions the board, the task, its rules or its
  folders. ([#50](https://github.com/jbutton/herdr-projects/pull/50))
- A `tailscale` command that never answers no longer holds up the board's jobs: each call made for a link is stopped
  after 10 seconds, the link is then a 127.0.0.1 one and the job goes on, and `jobs.log` says so. A new setting,
  `board.links` (`tailscale`, the default, or `local`), keeps every link the board makes on 127.0.0.1 without calling
  `tailscale` at all, and leaves the web UI's link as it is; a change counts for the next link, without restarting
  herdr.
  ([#51](https://github.com/jbutton/herdr-projects/pull/51))
- Delegating a task whose agent is still open applies `worker.agent` as it reads now: another model of the same program
  restarts the agent on it in its own conversation, another program takes the task over with the hand-over prompt, and
  the delegate and the task's log say what changed. An agent in a turn, or one that will not end, refuses the delegate
  and nothing changes. Until then `show` and `details` say what the live agent runs. `stop` says the agent stays open,
  and `stop --end` ends its program too, so the next delegate starts it with the current settings. A description
  changed with `describe` reaches an open agent with the next delegate or `tell`, once.
  ([#52](https://github.com/jbutton/herdr-projects/pull/52))
- Herdr's sidebar shows who is at work: a mark at the start of an entry's second row turns while the agent or its
  reviewer works (a yellow moon) or the board runs its own step, such as its check (a grey arc), so an entry no longer
  looks idle while the board checks it. `board.sidebarSpin` off keeps it still. A Coordinator you started again by
  typing into its pane no longer stays "could not be started" in the sidebar and on the board: once its program runs
  and nothing of yours waits to go in, the old error goes.
  ([#54](https://github.com/jbutton/herdr-projects/pull/54))
- A task whose finish sits in the board's check for `stall.after` without its reviewer starting now counts as stalled:
  its row says `Checking since 14:05, no reviewer yet`, and automations that wait for a stall and a coordinator on
  autopilot hear of it once. A step that hung before the review (a fetch, the setup) used to leave the task silent.
- Autopilot: a message of yours typed into a coordinator's tab during a wake's turn (queued while it works, or at its
  prompt) makes the rest of that turn yours, so what it runs on your word, such as a `coordinator restart` you said yes
  to, is no longer refused as the wake's. A wake may `finish` a task it looks after whose row says "Finishing" while its
  agent is at rest; a chat-only task still ends only when you say so. Work with nothing to merge whose review ends while
  you are talking to its agent is done but keeps its space open for you, instead of closing it.
  ([#56](https://github.com/jbutton/herdr-projects/pull/56))
- `ask.review reviewer` (off by default): when an agent stops to ask you a question that offers options (`(a) … (b) …`),
  the reviewer first checks each option against the repo's `reviewer.instructions`, the task and what it was told
  since, in a read-only mount, and says which rules each option keeps or breaks, quoting the rule, with its proof. The
  question then waits for you as before with that verdict beside it (the task panel's **Options**, `details <id>`);
  you still decide. A plan's review (`plan.approve reviewer`) is now given the repo's `reviewer.instructions` too.
  ([#57](https://github.com/jbutton/herdr-projects/pull/57))
- `autopilot.answerYours` (off by default): a coordinator on autopilot may answer a task of yours in its area that waits
  with a question, in a wake's turn and the turns after it until you type: `tell` its agent and `describe` the task,
  never a permission or approval prompt or a chat-only task, and nothing else of yours. `autopilot show` says so, and each answer is kept
  on the task under `sentByAutopilot` in `details`. A wake may also `describe` its own tasks now, whatever the setting.
  ([#58](https://github.com/jbutton/herdr-projects/pull/58))
- A task stopped to carry on by itself at its usage window's reset (`usage.extra defer`) or when its run window opens
  no longer shows herdr's sidebar a turning moon and `agent · working`: it says `waiting for the usage window` (or
  `waiting for its window`) beside a still `◷`, the board's own mark for a task that waits, which its board row now
  shows too, in the queue's colour. Every queued task gets the same `◷` in the sidebar.
  ([#59](https://github.com/jbutton/herdr-projects/pull/59))
- The README opens with an animation of the loop a task goes through, from the Coordinator through the check and the
  review to your yes, and shows the same loop as a diagram under "What it does", light and dark. Both are drawn from
  `assets/loop`. ([#62](https://github.com/jbutton/herdr-projects/pull/62))
- The repo is `jbutton/herdr-projects` now, not `herdr-projects-legacy`: releases, the doctor's install hint and the
  docs name it. The folders an old install was set aside in keep their `-legacy` names.
  ([#63](https://github.com/jbutton/herdr-projects/pull/63))
- The board never talks to Codex's app-server, whose sign-in OpenAI does not permit for other services (upstream
  Shepherdr dropped it in #1624): Codex's model names come from `codex debug models`, the sign-in they are for from
  `codex login status` ("ChatGPT sign-in", no longer with its plan), and whether a provider of yours needs a sign-in
  from Codex's `config.toml` alone. ([#66](https://github.com/jbutton/herdr-projects/pull/66))
- A guard on Claude agents' shell commands: a task's agent, its reviewer and the coordinator ask
  `herdr-projects guard` before each Bash command, which refuses what would take down every agent at once (`herdr
  server stop`, `herdr update`, `herdr session stop`, `herdr-projects update`, `pkill`/`killall` of herdr, Claude Code
  or Codex) and tells the agent to ask you. A command that only names one still runs. Codex agents have none yet.
  ([#67](https://github.com/jbutton/herdr-projects/pull/67),
  [how work gets done](docs/how-work-gets-done.md#the-guard-on-an-agents-shell-commands))
- Under `autopilot.answerYours yes`, a wake may also send a task of yours back to work while it waits at approval after
  a review that passed: `describe` gives it a new description and `tell` sends its agent back to work with it. Its next
  stop goes through the board review again, also when it changed no code, and approving and merging a task of yours it
  did not start stay yours. A permission prompt, a review that did not pass and a task outside its area stay refused.
  ([#68](https://github.com/jbutton/herdr-projects/pull/68), [your tasks' questions](docs/autopilot.md#your-tasks-questions))
- An agents view of Herdr's sidebar, off unless you turn it on (`herdr-projects set board.sidebar agents`): under the
  Coordinator's entry, the tasks that start later by themselves, each with an hourglass and when it starts
  (`⏳ ABC-7 starts 14:25 · 5B re-review`), soonest first, and each space cut to one line. Switching rewrites only the
  board's own block of Herdr's config; unset, the sidebar is as before. ([#69](https://github.com/jbutton/herdr-projects/pull/69),
  [the agents view](docs/sidebar.md#the-agents-view))
- The reviewer gets all of what was asked: a description, a summary by the agent or later instructions too long for its
  brief are whole in a file of the review's folder, which the brief names, saying that it must be read and that the part
  shown is not everything. Before, they were cut without a word. The same for a plan's review, the look at a question's
  options and the comparison of attempts. ([#70](https://github.com/jbutton/herdr-projects/pull/70),
  [how work gets done](docs/how-work-gets-done.md#the-finish-line))
- Claude takes `claude-opus-5-6` and `claude-sonnet-5-6`: a setting that names one is no longer refused.
  ([#71](https://github.com/jbutton/herdr-projects/pull/71))
- A later review reads only what came after the commit the last one looked at, with the findings that one left, also
  after a reply; before, any reply started a full review again, and a later round was still told to read the whole
  branch. A new finding in older code counts only if it is critical. `herdr-projects review <id> --full` asks for a full
  review. ([#72](https://github.com/jbutton/herdr-projects/pull/72),
  [what a later review reads](docs/gate.md#what-a-later-review-reads))
- A task whose base branch was merged and deleted at origin moves to the branch it was merged into, with its own commits
  alone (also after a squash or rebase merge) and its pull request with it; before, every sync failed without end and the
  task could not be approved. A move that conflicts goes to the agent with the command to run, and where no merge is
  found you are asked once which branch to use. ([#73](https://github.com/jbutton/herdr-projects/pull/73),
  [a base that was merged and deleted](docs/how-work-gets-done.md#a-base-that-was-merged-and-deleted))
- Autopilot waits `autopilot.gap` after any turn in its coordinator's chat, also one you typed straight into its
  terminal; before, only a wake or a message sent through the board counted, so a wake could come right after your own
  words. A wake still in the queue when you send such words waits for that gap too. Turning autopilot on wakes it at
  once as before. ([#74](https://github.com/jbutton/herdr-projects/pull/74),
  [when it wakes](docs/autopilot.md#when-it-wakes))
- A reviewer that never starts or freezes no longer holds a task until `review.timeout`: before its first work, an empty
  screen for 90 seconds, or one whose words stand still for 5 minutes, ends it. It is started once more, then
  `reviewer.fallback` reviews; no review round is counted, and the task's row says what happened.
  ([#75](https://github.com/jbutton/herdr-projects/pull/75),
  [a reviewer that never starts](docs/gate.md#a-reviewer-that-never-starts))
- A command Codex left running when its turn ended counts as running work, as Claude Code's background commands do: the
  check and the review wait until it has ended, then start by themselves. One whose process is gone holds nothing.
  ([#76](https://github.com/jbutton/herdr-projects/pull/76),
  [how work gets done](docs/how-work-gets-done.md))
- git over SSH never waits for a passphrase: every git command of the board that talks to a remote tells SSH not to ask,
  and has a time limit. An SSH command you set (`GIT_SSH_COMMAND`, `core.sshCommand`, `GIT_SSH`) is kept, also when a
  task starts, where it was ignored before. Deleting a merged branch at origin could wait forever; now it is stopped at
  `merge.pushTimeout` and the task's log says so. ([#77](https://github.com/jbutton/herdr-projects/pull/77),
  [git never waits for an answer](docs/how-work-gets-done.md#git-never-waits-for-an-answer))
- A program a task started that takes too much memory is ended before it takes the whole machine's. The new setting
  `limit.memory` is the most one process of a task may hold, compressed and swapped memory included: half of the
  machine's memory unless you set a size (`16g`) or `none`. The agent is told which command it was and the task goes on;
  the same command three times in one run stops the task, its work kept. The agent's own program is never ended, only
  named on the row. ([#78](https://github.com/jbutton/herdr-projects/pull/78), [memory](docs/limits.md#memory))
- A merge no longer waits for a workflow that is disabled on GitHub: it never runs, so the merge waited until
  `check.timeout` and then failed. The other workflows are waited for as before, and so is every one where GitHub does
  not say which are disabled. A disabled workflow no longer counts as GitHub's guard for the shorter check of a fix
  round either: with no other one, the full check runs.
  ([#79](https://github.com/jbutton/herdr-projects/pull/79),
  [how work gets done](docs/how-work-gets-done.md))
- `merge.checks` has a third value, `required`: a merge waits only for the checks that the target branch requires (its
  protection or rulesets), and only those can stop it, so a slow or failed optional check no longer holds it. Where
  nothing is required, or GitHub does not say, it acts like `github`, which stays the default.
  ([#80](https://github.com/jbutton/herdr-projects/pull/80),
  [only the required checks](docs/how-work-gets-done.md#only-the-required-checks))
- What an agent's program starts with itself (Codex's runtime helpers, its MCP servers) ends with the agent, after a
  clean-up and after an archive, where it was left running and named under `Still running, end it yourself`. A stop
  keeps it with the agent. A program started later, such as a dev server, is ended or named as before. The app server
  that all Codex agents share is ended only when no other Codex runs, so a task that ends or stops no longer cuts off
  the others. ([#81](https://github.com/jbutton/herdr-projects/pull/81),
  [what it left running](docs/disk-space.md#what-it-left-running))
- `archive.cleanup` (off by default): archiving a task removes its worktree too, by hand, with `archive --done` and by
  `archive.doneAfter`, for a repo whose tasks are archived without ever being done here. Only where nothing is lost: no
  unsaved file, no merge or rebase under way, every commit at a remote or landed (also by a squash merge), and nothing
  using it. Its branch stays unless its work has landed. The task says what went or why it was kept, and a restored one
  gets its worktree again from its branch. ([#82](https://github.com/jbutton/herdr-projects/pull/82),
  [when a task is archived](docs/disk-space.md#when-a-task-is-archived))
- A coordinator whose last message asks you something says `asks you` in herdr's agents list too, with the first line of
  the question, until you answer. On autopilot with today's wakes used, its row and its entry there say `no wakes left
  today`, when the next can come and what waits for it, and the next day's first wake names all of it. `autopilot show`
  counts the wakes: `Wakes: 6 of 24 used today`. ([#83](https://github.com/jbutton/herdr-projects/pull/83),
  [when today's wakes are used](docs/autopilot.md#when-todays-wakes-are-used))
- After a break the board no longer acts on old state. A reading that a usage window is full counts as unknown after 12
  hours with nothing newer: one waiting task goes on, and the rest follow once its first answer gave a new reading. An
  autopilot wake that was lost while the coordinator's program started no longer makes your next message an autopilot
  turn, and it is sent again later. `coordinator restart` starts the program on the model that `coordinator.agent` names
  now. ([#84](https://github.com/jbutton/herdr-projects/pull/84),
  [an old full reading](docs/extra-usage.md#an-old-full-reading))
- With `merge.checks required`, a merge waits for every run of a required check. Where a workflow runs for both the push
  and the pull request, only the newer run was looked at, so a merge was tried while the older one still went, and the
  task stopped at approval with `Pull request could not merge`. A run not listed yet is waited for too, and a merge that
  GitHub refuses while a required check runs goes on waiting.
  ([#85](https://github.com/jbutton/herdr-projects/pull/85),
  [only the required checks](docs/how-work-gets-done.md#only-the-required-checks))
- Under `autopilot.answerYours yes`, a wake may also move on a task of yours that is stuck through the board's own
  fault: `finish` one whose row says `Finishing` while its agent is at rest, and `retry` one whose instructions the
  board could not send. Not once you acted in the task's own tab since; everything else of yours stays refused, and the
  refusal says which condition is missing. `autopilot show` names these tasks, `details <id>` keeps what it did.
  ([#86](https://github.com/jbutton/herdr-projects/pull/86), [your stuck tasks](docs/autopilot.md#your-stuck-tasks))
- A task no longer stays at `Finishing` because its Claude Code agent read a text that quotes the launch of a background
  agent: only a real launch counts as a helper at work.
  ([#86](https://github.com/jbutton/herdr-projects/pull/86), [how work gets done](docs/how-work-gets-done.md))
- `autopilot.afterYours` (off by default): a coordinator on autopilot may queue a task of its own after tasks of yours in
  its area, with `add --after` or `after`, so what should follow your running task no longer waits until you next write.
  It counts against the tasks a day when it is added, holds none of the tasks at once while it waits (nor do its
  tasks chained behind it), and starts by itself into a free one. If your task fails, is stopped or is archived without being done, it waits for you.
  ([#87](https://github.com/jbutton/herdr-projects/pull/87),
  [queued after your tasks](docs/autopilot.md#queued-after-your-tasks))
- A done task whose agent is Claude Code is cleaned up, and archives itself after `archive.doneAfter`, again: the git
  file watcher Claude Code keeps running for itself was taken for a command of yours (`Kept: … sh exec (pid …) runs in a
  group of its own`). Tasks kept for that reason go with the next pass. A command of yours beside it still keeps the
  space open.
  ([#88](https://github.com/jbutton/herdr-projects/pull/88),
  [what counts as in use](docs/how-work-gets-done.md))
- `archive.cleanup` removes the worktree of an archived task again: the command line refused the option its clean-up is
  started with, so nothing was removed and nothing was said. A task archived meanwhile keeps its worktree: restore it and
  archive it once more. A clean-up that does not start now says so on the task (`Kept: … (its clean-up did not start, or
  was cut off)`). Starting a working agent again after it went away failed for the same reason, and works again.
  ([#88](https://github.com/jbutton/herdr-projects/pull/88),
  [when a task is archived](docs/disk-space.md#when-a-task-is-archived))
- A coordinator on autopilot no longer misses a finished task because its wake got lost (typed in while Claude Code's
  `/usage` page was open, for example): a wake that is not in the conversation after 15 minutes is sent again, with what
  came in meanwhile. After three lost in a row its row says `needs you`. Where the board cannot tell whether a wake
  arrived, it does not send it again, and its panel says so.
  ([#89](https://github.com/jbutton/herdr-projects/pull/89), [when it wakes](docs/autopilot.md#when-it-wakes))
- The coordinators stand out in Herdr's sidebar: their tabs' names (`Coordinator`, `vm-str coordinator`,
  `gtm coordinator`) are bold and sky blue, and a space the board opens for one is named after it with a star
  (`★ Coordinator`). A space that is already open keeps its name. Sidebar rows the board added before get the colour at
  Herdr's next start or when the board opens.
  ([#90](https://github.com/jbutton/herdr-projects/pull/90),
  [Herdr's sidebar](docs/sidebar.md#the-reviewer-the-coordinator-and-the-spaces))
- A `config.json` that is not valid JSON (a comma too many) is never saved over: a `set`, or the board giving a repo its
  key, used to replace the whole file and lose every other setting in it. `set` now says where the mistake is and changes
  nothing.
  ([#91](https://github.com/jbutton/herdr-projects/pull/91),
  [the places](docs/settings.md#the-places))
- `approve --anyway` past GitHub's failed checks counts only for the commit and the failed checks you were shown. When
  main is merged in first, or another check fails, nothing merges and the task waits for you again; it used to merge
  without looking.
  ([#91](https://github.com/jbutton/herdr-projects/pull/91),
  [GitHub's checks](docs/how-work-gets-done.md#githubs-checks-must-pass-first))
- After "GitHub's checks did not finish", `approve --anyway` merges without them, as that message says; it used to wait
  for them all over again.
  ([#91](https://github.com/jbutton/herdr-projects/pull/91),
  [GitHub's checks](docs/how-work-gets-done.md#githubs-checks-must-pass-first))
- Dates and times come from the `jiff` library: `chrono`, used until now, is no longer maintained. On the night the clock
  goes back, a schedule or a window at a time that comes twice (02:30) now counts from the first of the two, as the docs
  say; it was the second.
  ([#93](https://github.com/jbutton/herdr-projects/pull/93))
