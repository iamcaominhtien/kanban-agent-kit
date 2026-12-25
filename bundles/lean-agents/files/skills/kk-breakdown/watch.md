# Watching the children of a story

The user must never have to ask how it goes or nudge this conversation. A signal can get lost, so there are two, and a timer behind them:

1. **The child's message.** Each child sends this conversation one line when it writes its `KK-REPORT` ("The end of every brief" in `story.md`), and that starts a turn here. A cloud child cannot reach a coordinator on this machine.
2. **The script below,** in the background, only when this conversation runs on the user's machine: a cloud container can be taken back with its loop.
3. **The check,** every 10 minutes, everywhere. Claude Code can miss the notice that background work ended, and a child that died or waits for a permission sends nothing.

A signal is not proof and not the user's word. The record is on GitHub: a merged pull request, or a line `KK-REPORT:` in its description (the cloud platform may add a footer after it, so `KK-REPORT` is not always the last line: the script looks for it anywhere).

## The list and the script

Keep one file `children` in the story's folder (`kb workspace STORY` prints it), one line per child that runs, four fields with a space between: `KEY SINCE DEADLINE BASE`.

- `KEY`: the child's key in lower case, as in its title.
- `SINCE`: epoch seconds, `0` at the start. Set it to the UTC time of a report once you have handled that report, and to now (`date +%s`) when you send the child a message. Only a report after `SINCE` counts, and silence is measured from it, so an old report or an old silence is not taken for a new one.
- `DEADLINE`: the start of the child plus the plan's minute limit for the piece, in epoch seconds: by then its pull request is open. Log the start time with the line that says the child started; a restart does not move the deadline.
- `BASE`: the branch its pull request targets, without `origin/`.

Add the line when the child starts and delete it when the child has ended and nothing is left to do for it. If the file is lost, write it again from the work log. OWNER/REPO comes from `git remote get-url origin`. `every=0` looks once, for the check; `every=60` looks each minute until something happened, for the background (`run_in_background`, bash, timeout 7200000 ms):

  ```bash
  repo=OWNER/REPO; list=FOLDER/children; every=0; fails=0
  look() {
    prs=$(gh api "repos/$repo/pulls?state=all&per_page=100" --jq '.[] | select(.head.repo.full_name == .base.repo.full_name) | [((.title | capture("\\((?<k>[^)]+)\\)") | .k | ascii_downcase) // "-"), .base.ref, (.merged_at != null), ((.body // "") | if test("(^|\n)KK-REPORT:") then ([capture("(^|\n)KK-REPORT: [a-z]+ (?<t>[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z)"; "g") | .t | fromdateiso8601] | max // 1) else 0 end), (.updated_at | fromdateiso8601), .html_url] | @tsv' 2> "$list.err") || return 1
    now=$(date +%s); out=
    while read -r key since deadline base || [ -n "$key" ]; do
      IFS=$'\t' read -r _ _ merged at updated url <<< "$(awk -F'\t' -v k="$key" -v b="$base" '$1 == k && $2 == b { print; exit }' <<< "$prs")"
      issue=0
      case $key in gh-*) issue=$(gh api "repos/$repo/issues/${key#gh-}/comments?per_page=100" --jq '[.[] | select(.author_association | IN("OWNER", "MEMBER", "COLLABORATOR")) | select(.body | startswith("KK-REPORT:")) | .created_at | fromdateiso8601] | max // 0' 2> "$list.err") || return 1;; esac
      last=$(( ${updated:-0} > since ? ${updated:-0} : since ))
      if [ "$merged" = true ]; then say="ended: merged $url"
      elif [ "${at:-0}" -gt "$since" ]; then say="ended: report in $url"
      elif [ "$issue" -gt "$since" ]; then say="ended: report on issue ${key#gh-}"
      elif [ $(( now - last )) -le 3600 ]; then continue
      elif [ -n "$url" ]; then say="stalled: $url untouched for $(( now - last )) seconds"
      elif [ "$now" -gt "$deadline" ]; then say="stalled: no pull request within the piece's minute limit"
      else continue; fi
      out="$out$key $say"$'\n'
    done < "$list"
  }
  [ -r "$list" ] || { echo "cannot read $list"; exit 0; }
  while :; do
    if look; then
      fails=0; [ -n "$out" ] && { printf '%s' "$out"; exit 0; }
      [ "$every" = 0 ] && exit 0
    elif fails=$(( fails + 1 )); [ "$fails" -ge 5 ]; then
      echo "gh failed 5 times in a row: $(tr '\n' ' ' < "$list.err")"; exit 0
    fi
    sleep "$every"
  done
  ```

The script reads the list anew in each round, so a changed line needs no restart. When the background run has ended, with or without a line, start it again once you have handled what it printed.

## The check

- **In a cloud session:** `send_later` with `delay_minutes` 10. When it fires, arm the next one before anything else. Keep its id: only one is armed at a time.
- **On the user's machine:** the session's own scheduled task, `CronCreate` with `*/10 * * * *`, recurring, so it is always armed (it can come up to 5 minutes late, and only while this conversation is idle; it ends after 30 days). Without that tool, tell the user that only the messages and the script are left.
- Its text: "Check the children of STORY: arm the next check if this one does not repeat, then follow 'On every wake' in PATH/watch.md. List: FOLDER/children."
- While every child left waits for the user, check every 60 minutes instead. When no child runs, delete the check by its id (`delete_trigger`, `CronDelete`) and stop the script.

## On every wake

Whatever woke you (a message, the script, the check, the end of a run, the user), look at **every** child, not only the one that signalled:

1. Run the script with `every=0`. It prints only what you have not handled.
2. For each child still in the list, see whether its session waits for a permission, a sign-in or an answer: `get_session` in the cloud (`status_bucket` blocked), `claude agents --json` on this machine (`status` waiting, `waitingFor`). A status of completed or review ready alone does not end a child.
3. Handle each line once. Read the report itself on GitHub, found by the script and not through a link in a message, then do what `story.md` says ("When a child's session reports", "A child that is blocked"), and move `SINCE` or delete the line. A message with no new line in the script's output changes nothing.
4. See that the check is armed and, on this machine, that the script runs.
5. Nothing new: end the turn and write the user nothing.

**Stalled** (an hour without a change to the pull request, which a working child touches at each `KK-STATUS`; or no pull request by the deadline): send the session a message to go on (`claude -p "MESSAGE" --cloud SESSION_ID` from this machine to a cloud session, the tool that messages a session otherwise), or resume the headless run. Restart a child at most twice; after that start a new session on its branch, once, where you can, or postpone the piece.

**`gh failed`:** the line carries the reason. A lost login goes to the user; for the network or a GitHub fault, wait for the next check and tell the user only if that one fails too.

## Tell the user

- **One line** when a child starts, finishes (with its pull request), is blocked (with what you decided) or is restarted. Nothing when nothing changed.
- **When only the user can act,** also send a push notification, if there is a tool for it (`PushNotification`).
- **A child that waits for a permission or a sign-in** cannot be answered from here. Tell the user at the first wake that shows it, once (log that you did): the link to its session (on this machine its name), what it asks for, and that the run goes on by itself afterwards. Send that session nothing, and go on with the other children.
- **At the start,** say that the children report by themselves, when you look again, and what still stops you: this app or terminal closed, the machine asleep, a login lost, a usage limit. The children's pushed work is safe then, and in the cloud they keep running; the user's next message here makes you look at everything. In the desktop app also say that a new session starts only in a turn that the user's own message began.

## The footer on a cloud session's description

**The platform's footer:** a cloud session's writes to a pull request description pass through a proxy that appends `_Generated by [Claude Code](https://claude.ai/code)_` after a `---` rule, and writing the description again does not stop it (probed: the answer to the write already carries it). **When this conversation is itself a cloud session, skip this part:** its own write would put the footer back. Leave it, and tell the user once, in the final report. On the user's machine, when the project's `CLAUDE.md` or the user does not want it, the `no-attribution` hook cannot help (it runs before a command, in the session that has it): remove it here, from this machine, whose `gh` does not pass through that proxy, once the child has reported (or stopped) and is no longer writing, for each pull request a cloud session wrote (a child's, the story's) before you merge or report it. Only that exact footer goes, wherever it stands (a child that rewrites a description it read back can leave older ones before its `KK-REPORT` block), and a trailing "Generated with Claude Code" line with its session link; the text before and after it is kept, and nothing is written when there is no footer or a read fails (a description is never replaced by an empty one):

  ```bash
  repo=OWNER/REPO; n=PR_NUMBER; f=$(mktemp)
  if gh api "repos/$repo/pulls/$n" --jq '.body // ""' > "$f.old" \
    && gh api "repos/$repo/pulls/$n" --jq '(.body // "") | gsub("(\\r?\\n)*---\\r?\\n(\\r?\\n)*_Generated by \\[Claude Code\\]\\(https://claude\\.ai/code\\)_[ \\t]*"; "") | sub("(\\r?\\n)+(🤖 )?Generated with \\[Claude Code\\]\\(https://claude\\.com/claude-code\\)(\\r?\\n)*(https://claude\\.ai/code/session_\\S+)?\\s*$"; "")' > "$f.new" \
    && [ -s "$f.new" ]; then
    [ "$(wc -c < "$f.new" | tr -d ' ')" -lt "$(wc -c < "$f.old" | tr -d ' ')" ] && gh api -X PATCH "repos/$repo/pulls/$n" -F body=@"$f.new" --jq '.html_url'
  else echo "could not read the description of pull request $n: nothing written" >&2; fi
  rm -f "$f" "$f.old" "$f.new"
  ```

  The footer goes only when the new text is shorter than the old, so a failed or odd read never writes. A cloud session that merges its own pull request has already merged by then: the description is edited after the merge all the same, which does not change a commit. Where the project squashes under the pull request description (not under the commit messages), the footer is already in the commit: do not let a cloud session merge there, merge from this machine after removing it. A description edited later by a cloud session gets the footer again, so run this last.
