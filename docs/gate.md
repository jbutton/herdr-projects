# The gate

**The reviewer describes; the board decides.** The reviewer lists what is wrong, each finding with a severity. The
board then applies fixed rules: the work **passes** when no finding of its own is `major` or worse (`review.mustFix`).
Otherwise it goes back to the agent to fix, at most `review.rounds` times, and then waits for you.

## What the reviewer gives

No score and no merge advice. Every round it answers one fixed question, "Does the change do what the task asked?"
(`meets`), and lists its findings. Each finding has:

- a severity (below);
- a subject, and a [short title](titles.md) of it;
- where it is;
- a proof: what the reviewer actually ran or saw;
- whether it was there before the task (`preexisting`).

The severity says what the fault does:

| Severity | Means |
| --- | --- |
| `critical` | only one of four: a fault a user would hit in ordinary use; data that is lost or wrong; something unsafe; a requirement the task states plainly that is not built. A missing picture, a line of a document, or proof that cannot be had on this machine is not critical |
| `major` | a real fault in an unusual case; a claim that is not proven (a fix not shown to work, a test that cannot catch its bug); a document that states something false |
| `minor` | correct but could be better: wording, naming, a small inaccuracy, a narrow gap |
| `trivial` | a note; nothing to do |

## The board's rules

- **The reviewer's own findings decide.** `meets: false` adds a critical finding of the board's own ("The change does
  not do what the task asked") only when the reviewer listed nothing at all. Beside real findings, the board adds
  nothing. (That line used to be 67 of 292 findings, and 28 of 76 failed rounds had no critical finding of the task's
  own.)
- **A critical finding with an empty proof counts as major.**
- **A pre-existing finding never sends the work back**, and never becomes a task. A round whose findings are all
  pre-existing passes, whatever `meets` says. The review lists them as `pre-existing`, the agent is told to leave them,
  and nothing else is done. Add a task yourself for one you want fixed.
- **Pass:** no finding of the task's own at or above `review.mustFix` (`major` by default). A pass is what "may merge"
  means everywhere: a task with `merge.by: itself` merges ([merging by itself](#merging-by-itself)), an approved merge
  that was repaired goes through, and the board says `Pass`.
- **Fail:** the work goes back to the agent by itself, at most `review.rounds` times. Findings at or above the gate are
  sent as required, the rest as optional. When the cap is reached and it still fails, it stops and waits for you. With
  a fallback agent set (`worker.fallback`), the next agent on that list takes over first, with the open findings and
  rounds of its own ([the fallback agent](fallback.md)).
- **A later review reads only what is new**, whether the last one passed or failed and whether or not somebody replied
  in between ([below](#what-a-later-review-reads)).
- **`review.rounds 0`** sends nothing back by itself: findings wait for you (`Ctrl+R` sends them). The review is still
  judged at `review.mustFix`, and a failed one never merges by itself.
- **`review.timeout`** (`20m`, or `none`) is how long one review may take: past it the review fails (`review timed out
  after 20m (review.timeout)`) and goes on as any failed review does. `limit.time` is another thing: it stops any run,
  the agent's too, keeps its work and waits for you ([limits](limits.md)).
- **A review that ends without a verdict** (it timed out, the reviewer exited or its terminal closed, its verdict was
  not valid) shows the reviewer's last screen in the failure: its last 8 lines, read before its tab closes. A dialog
  that stopped it (one herdr did not report as a dialog) is there to see, before you retry.
- **A reviewer that never starts or freezes** is ended long before `review.timeout`
  ([below](#a-reviewer-that-never-starts)).

Findings below the gate still show on the review page, in the task panel and in a comment on the pull request, marked
as not required. `review.prComment` turned off, the board posts no review comment on the pull request: the review
still runs, is judged at the gate and shows on the review page and in the task panel.

## A reviewer that never starts

Until the reviewer's first saved turn shows work, the board reads its screen every few seconds, and ends it when either
holds:

- **Empty:** its screen has shown nothing for 90 seconds since it was started. The command that started it, or the
  brief its terminal only echoes, is nothing. The brief is typed in once the program has drawn something.
- **Still:** the words on its screen have not changed for 5 minutes. A spinner, a timer or a token count that moves is
  no new word.

It is then started once more, and the task's row says so: `The reviewer was started again: its screen stayed empty for
90 seconds`. Stuck again, the next one on `reviewer.fallback` reviews ([the fallback agent](fallback.md#the-reviewer));
with nobody left the review fails and says why. None of these tries counts as a review round. The look at a plan and at a
question's options works the same way.

- **Work** is a word, a token count, a finished turn or an error in its saved conversation. From then on only
  `review.timeout` limits it, however long a build keeps its screen still. The board does not read every program's
  conversation (OpenCode's, say): for those, new words on the screen after the brief went in count as work.
- **A start herdr gives up on** (Codex, after a minute) counts too, as long as the program still runs and its screen does
  not say what is wrong. A sign-in page or an unknown argument fails the review at once, as ever.
- **A brief it does not take**, on a screen that stands still, is such a freeze. On a screen that moves the review fails
  with `its brief sits unsent in its box`.
- **A dialog** herdr reports is not a freeze: the task says the review needs you, for as long as it takes.
- A gap of more than a minute in the looks (the machine slept) starts the count again.

Code: `crates/flow/src/finish/review_stuck.rs`.

## What a later review reads

Once a review has finished, the next one gets the findings it left and the change since the commit it looked at, not the
whole branch again.

- Each earlier finding is checked: still open, it comes back under its number; fixed, it is left out.
- A new finding in what came after that commit counts as in any review. The reviewer marks one in older code as
  `outside`: it counts only if it is critical, with proof. Anything smaller there is left out, and the review says how
  many were (a pre-existing fault is still noted).
- Main merged in is not new work, and the command the reviewer is given leaves it out. Only how its conflicts were
  settled is shown.

The review is a full one, of everything on the branch:

- the first time;
- when the branch no longer holds the reviewed commit (it was rebased, amended or started again), or that commit is on
  main already;
- when the task's description changed since that review began;
- when you ask for one: `herdr-projects review <id> --full`. Work that waits for your yes is checked and reviewed at
  once. For any other task, its next review is a full one.

Work with no commit to go by (a report, work outside a repo) has no such range. There, only a round the review sent back
is a later one, and it takes a new finding only if it is critical. A reply from you starts a full review again.

## Merging by itself

By default, finished work waits for your yes (`merge.by: you`). With `merge.by: itself` it merges by itself the moment
it is green.

```
herdr-projects set merge.by itself                  every task
herdr-projects set merge.by itself --repo <name>    one repo's tasks
herdr-projects set merge.by itself --task <id>      one task (or: delegate <id> --merge.by itself)
herdr-projects unset merge.by                       take the choice back
```

Or tell the Coordinator "auto-merge this one" or "always auto-merge". The task panel shows it as `Merge`.

### What "green" means

The check passed, the review passed the gate (or the task is not reviewed), the branch is up to date with main with no
conflict, and the pull request has no failed check or requested change.

### Only the reviewed commit merges

The board remembers the commit the review saw and merges exactly that. A commit that reached the branch or the pull
request afterwards stops the merge, and is checked and reviewed first. (GitHub, asked right after the board's own push,
may still name the commit before it. That is not such a commit: while the branch at the remote is the reviewed one, the
board asks again.)

### Main moved since the review

The task catches up and merges, with nobody asked. The board merges main into the branch itself and runs the check on
the result.

- Clean merge and the check passes: the review still stands and the task merges at once. Such a merge of the board's
  own counts as reviewed. Any other new commit does not.
- The merge conflicts, or the check fails after it: the task goes back to its agent to repair. What the agent made of
  it is reviewed before it may merge, the conflicts it resolved included.

### One at a time

Every merge moves main under the tasks behind it, so a repo's tasks merge in a line: one catches up, is checked and
merges, then the next, in the order they became ready.

- A waiting task says `Waiting to merge: <id> goes first`.
- It is not brought up to date before its turn, so it catches up once, not once per merge ahead of it.
- A task that must be reviewed again leaves the line, and joins it again after.
- The line moves with the board closed too.

### What still stops and asks you

- a review that still fails the gate after its rounds;
- checks on GitHub that still fail after the rounds, or never finish (`merge.checks`);
- a merge that failed;
- a login, a question or a permission request from the agent;
- a checkout of yours on another branch;
- **a task you stepped into after it asked you** (a reply to its agent, a turn in its terminal, stopping it or
  delegating it again) asks you again too, once. `set merge.by itself --task <id>` on that task says you do not need
  to be asked. One you stopped or delegated again while it still worked was not asking: its new round is checked and
  reviewed again, and merges by itself when it passes.

Sending the board's own words back to the agent (the review, or what went wrong: `Ctrl+R`, `review`, `fix`) is not
stepping in. You added nothing of your own, the repair is checked and reviewed, and it merges by itself when it passes.

An older version did count that as stepping in, and left such tasks waiting for a yes. Such a task is let go only where
the board can prove it from what its agent was told: its task once, before any review, and since then nothing but
reviews of its own, letter for letter as the board words them. With anything else in that conversation (a failure's
details sent back included: they are not kept, so they cannot be told from words of yours), or a conversation the
board cannot read (only Claude Code's can be), the task asks you once more. A hold made after the board stopped
counting a send-back is never lifted this way.

### It counts from the moment you change it

Also for tasks under way.

- **Turned on:** a running task merges when it turns green, and a green task already waiting for your yes merges at
  once. Turned on for every task, that is every such task: look at what is waiting first.
- **Turned off:** a task waiting to merge by itself (for GitHub's checks or a merge queue) goes back to waiting for your
  yes. So does one whose merge the board had started but not yet made: the setting is asked again right before the
  merge.

### A repo cannot switch it on for itself

A repo's own committed file cannot turn this on. `"land": "auto"` in `.herdr-projects.json` used to; that file now holds
seven facts only ([settings](settings.md)). So code an agent writes can never make its own work merge unasked. To merge
by itself in one repo, say so yourself: `set merge.by itself --repo <name>`. `show <id>` says what a task really runs
on, and where each value comes from.

## Landed through code review on GitHub

For a repo whose work must never be landed by the board, where code review and the merge happen on GitHub:
`merge.by: none`. Its tasks push to their pull request as any task does, and someone reviews and merges it on GitHub.

```
herdr-projects set merge.by none --repo <name>    one repo's tasks
herdr-projects set merge.by none --task <id>      one task (or: delegate <id> --merge.by none)
herdr-projects unset merge.by --repo <name>       take the choice back
```

- **It waits as ready for code review.** A task whose review passed waits with `Review passed: ready for code review`
  (and what the review found, `· 2 minor`) where any other says `Approve to merge?`: on its row, in its message (so in
  `list` and `details`) and on the web board. With no review (`review.when never`) it says `Ready for code review`; a
  review that failed says only that, as any task's does.
- **Nothing lands it here.** `approve <id>` is refused, `--anyway` too: `this repo is landed through code review on
  GitHub, not by the board (merge.by none)`. The yes key says the same at once, its hint is not shown, and a coordinator
  on autopilot is never woken to say a yes there is none of. A merge you approved before it was set, and not made yet
  (its runner still to come, or waiting for GitHub's checks or merge queue), is called off: the task waits for code
  review instead. A pull request GitHub already has in its merge queue is taken out of it first (switching auto-merge
  off does not do that); while GitHub refuses, the task stays as it is, says `Still in GitHub's merge queue`, and the
  board tries again.
- **The rest is any task's.** Its review rounds, its check, GitHub's checks, the fallback agents, catching up with main
  and the autopilot's other work run as they do under `merge.by: you`.
- **It counts from the moment you change it.** A task that already waits says it again at the board's next look, and
  says `Approve to merge?` again when you turn it back.

The task panel shows it as `Merge  by code review on GitHub`.

## When the agent stops with an error or a question

- **An error, a usage limit, a cut-off or a refusal** is saved as "Agent stopped" with the real text. A provider error
  that passes by itself is retried first ([a turn cut off by the provider](provider-errors.md)).
- **A login error** makes the task "Needs a login", and that comes first. Older failure details are not sent, and
  pull-request feedback does not wake the agent, until you have logged in and then replied, pressed `Ctrl+R` or typed
  in the agent's terminal.
- **A question.** A turn only waits on you when the agent ran `report … --state blocked`. A final message that merely
  ends in a question goes on to check and review, and you still approve at the end
  ([an agent that waits for you is not finished](waiting-for-you.md)).
