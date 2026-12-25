# Children as headless runs in a terminal

- **Autonomous** (`Run: autonomous` in `For shipping`): start every child, and the story's own run, as a headless run with the commands of "In a terminal" below, also when a tool that starts sessions exists or this conversation is a cloud session. `run-desktop.md` and `run-cloud.md` do not apply. This conversation owns each run from start to end:
  - **Start:** a headless run needs no turn of the user, so start each child when it is ready, at most three at a time on one machine. Log the id of the background task with the line that says the run started. With no board, WS is a folder outside the repository (`~/story-runs/KEY-slug`). In a cloud container, add to the brief: "Push after each finished part, if the plan allows it."
  - **Know its state:** the harness calls you back when a run ends. Read its `result`, check it as "When a child's session reports" in `story.md` says, then act at once: merge it only if the user's Merge answer allows it and `kk-ship`'s step 11 gates (its `finish.md`) hold, answer it, or start the next child. `watch.md` finds a run whose end nobody told you and one that hangs (stalled). Stop a stalled run by the id of its background task (if the id is lost, `pgrep -f UUID`, check that it is only that run, and stop that process id; never by a process name) and resume it, within the two restarts.
  - **Answer it:** resume a run only when its background task has ended, or two processes share one worktree. When its `KK-REPORT` is written and the task still runs 10 minutes later, stop it by its task id first. Then settle it as "A child that is blocked" in `story.md` says and resume it with the answer.
  - **A usage limit, a login or a billing failure** stops every run and is not a restart: start nothing more. At a usage limit, resume at the reset time the error names. For a login or billing failure, tell the user in one line what to do and look again at each check.
  - **When this machine is lost** (a cloud container taken back, a restart), the runs die with it. What was pushed is on GitHub: read the story ticket and each pull request. Resume a run whose worktree and session are still there. For another, write its brief again and start a run with a new UUID: on its pushed branch (`git fetch origin && git worktree add -B worktree-CHILD .claude/worktrees/CHILD origin/BRANCH`, with the brief of "A child already in progress" in `story.md`), or as new when nothing was pushed. This is not one of the two restarts.
  - **Tell the user** at the start which pieces run and that they need do nothing, afterwards as "Tell the user" in `watch.md` says. A run that has ended opens with `claude --resume SESSION_ID` in its worktree. If they ask to watch, write `Run: watched` in `For shipping`, ask Where if it was never answered, and start the other pieces as sessions, with the file `story.md` names.
  - **Clean up:** once a child is merged and its background task has ended, `git worktree remove` its worktree, without `--force`; its local branch stays. One that is not clean stays too and is named in the final report.
- **In a terminal** (no tool that starts a session, or `Run: autonomous`): each ready child is a headless run in the background (`run_in_background`, with the command's timeout set to 7200000 ms, the most it takes; a run cut off there is resumed, not started again). Do not build the child here. Its files go in the story's folder: WS below is the `path` that `kb workspace STORY` prints, written out in full in each command.

  ```bash
  git fetch origin && git worktree add -b worktree-CHILD .claude/worktrees/CHILD BASE && cd .claude/worktrees/CHILD && \
  BASH_DEFAULT_TIMEOUT_MS=1800000 BASH_MAX_TIMEOUT_MS=7200000 CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS=7200000 \
    claude -p --session-id UUID --model MODEL --effort EFFORT --permission-mode auto --permission-prompts none \
    --output-format json < "WS/CHILD-brief.md" > "WS/CHILD-run.json"
  ```

  - `CHILD-brief.md` holds the brief in `story.md` with "The end of every brief". MODEL and EFFORT are this conversation's ("Model and effort" in `story.md`).
  - The three variables: a command gets 30 minutes, or up to 2 hours when it asks, and the run waits at most 2 hours for its background work after its last turn.
  - `auto` still refuses risky commands; `--permission-prompts none` refuses anything that would wait for an answer. Use `bypassPermissions` only when the user asked for it.
  - The worktree is made with `git`, in the folder `.claude/worktrees/CHILD` from BASE; not with `claude --worktree`, which starts from the main branch and misses what the story has merged. The story's own run works on the story branch: use `git worktree add --detach .claude/worktrees/STORY origin/story/KEY-slug`, and its brief says to push with `git push origin HEAD:story/KEY-slug`. A headless run does not remove its worktree: tell the user its path once the child is merged (an autonomous run removes it).
  - When it ends, read only its `result` (`jq -r .result "WS/CHILD-run.json"`). A file with no `result` after about 2 hours is a run that was cut off: resume it with the logged UUID and the message "Your process was cut off. Go on from your work log." That is not one of the two restarts while its pull request or work log has moved since the last start. If the command failed otherwise, or the file has no `result` (an older `claude` without these flags, auto mode not available, a login or billing failure), tell the user what its error says; do not work around it.
  - Log where the run lives, so a later session finds it: when it starts, `kb log CHILD add "headless run started: session UUID, worktree .claude/worktrees/CHILD"` (a new UUID: `uuidgen`); when it ends, `kb log CHILD add "headless run: session SESSION_ID, worktree PATH"`.
  - A question in the result is answered here ("A child that is blocked" in `story.md`). Send the answer back in the background (`run_in_background`), like the first run (THE_THREE_VARIABLES are its), to a new output file, and read the `session_id` again from that file:

    ```bash
    cd WORKTREE && THE_THREE_VARIABLES \
      claude -p --resume SESSION_ID --permission-mode auto --permission-prompts none --model MODEL --effort EFFORT \
      --output-format json < "WS/CHILD-answer.md" > "WS/CHILD-run-2.json"
    ```

  - With no `claude` command either, stop and give the user, for each ready child, the filled-in brief of `story.md` to paste into a new session. Go on when they say a child is done.
