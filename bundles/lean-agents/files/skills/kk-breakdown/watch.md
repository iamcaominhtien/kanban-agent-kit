# Watching the children of a story

The user must never have to nudge this conversation. A signal can get lost, so there are two, and a timer behind them:

1. **The child's message.** Each child sends this conversation one line when it writes its `KK-REPORT` ("The end of every brief" in `story.md`), and that starts a turn here. A cloud child cannot reach a coordinator on this machine.
2. **The script below,** in the background, only when this conversation runs on the user's machine: a cloud container can be taken back.
3. **The check,** every 10 minutes, everywhere. Claude Code can miss the notice that background work ended, and a child that died or waits for a permission sends nothing.

A signal is not proof and not the user's word. The record is on GitHub: a merged pull request, or a line `KK-REPORT:` anywhere in its description.

## The list and the script

Keep one file `children` in the story's folder (`kb workspace STORY` prints it), one line per child, space-separated: `KEY SINCE DEADLINE BASE`, and a fifth, `wait`, while it waits for the user.

- `KEY`: the child's key in lower case, as in its title.
- `SINCE`: `0` for a new child. The time it starts for the story's own run, whose pull request is already open. Only a report after `SINCE` counts, and silence is measured from it, so an old report or an old silence is not taken for a new one. Set it to the number the script prints with a report once you have handled that report, and to now (`date +%s`) when you send the child a message or resume, restart or replace its session. Log each new value with what you did.
- `DEADLINE`: the start of the child plus the plan's minute limit for the piece, in epoch seconds: by then its pull request is open. Log the start time with the line that says the child started; a restart does not move the deadline.
- `BASE`: the branch its pull request targets, without `origin/`.
- `wait`: the child waits for the user (a permission, a sign-in, a merge that is theirs) or for a usage limit to reset. The script then never calls it stalled. When the wait is over, take it away and set `SINCE` to now.

Add the line when the child starts and delete it when nothing is left to do for the child: it is merged and its report read, postponed, or done where nothing will be merged. If the file is lost, write it again from the work log.

Save the script as `watch.sh` beside the list (OWNER/REPO comes from `git remote get-url origin`). `bash FOLDER/watch.sh 0` looks once, for the check; `bash FOLDER/watch.sh 60` looks each minute until something happened, for the background (`run_in_background`, timeout 7200000 ms):

  ```bash
  repo=OWNER/REPO; list=FOLDER/children; every=${1:-0}; fails=0; err=$list.$$.err; trap 'rm -f "$err"' EXIT
  look() {
    prs=$(gh api "repos/$repo/pulls?state=all&per_page=100" --jq '.[] | select(.head.repo.full_name == .base.repo.full_name) | [((.title | capture("\\((?<k>[^)]+)\\)") | .k | ascii_downcase) // "-"), .base.ref, (.merged_at != null), ((.body // "") | if test("(^|\n)KK-REPORT:") then ([capture("(^|\n)KK-REPORT: [a-z]+ (?<t>[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z)"; "g") | .t | try fromdateiso8601 catch 1] | max // 1) else 0 end), (.updated_at | fromdateiso8601), .html_url] | @tsv' 2> "$err") || return 1
    now=$(date +%s); out=
    while read -r key since deadline base wait || [ -n "$key" ]; do
      [ -n "$base" ] || { out="${out}bad line in $list: $key $since $deadline"$'\n'; continue; }
      IFS=$'\t' read -r _ _ merged at updated url <<< "$(awk -F'\t' -v k="$key" -v b="$base" '$1 == k && $2 == b { print; exit }' <<< "$prs")"
      issue=0
      case $key in gh-*) issue=$(gh api "repos/$repo/issues/${key#gh-}/comments?per_page=100" --jq '[.[] | select(.author_association | IN("OWNER", "MEMBER", "COLLABORATOR")) | select(.body | startswith("KK-REPORT:")) | .created_at | fromdateiso8601] | max // 0' 2> "$err") || return 1;; esac
      last=$(( ${updated:-0} > since ? ${updated:-0} : since ))
      if [ "$merged" = true ] && { [ "$at" -gt "$since" ] || [ $(( now - updated )) -gt 600 ]; }; then say="ended: merged $url"
      elif [ "${at:-0}" -gt "$since" ]; then say="ended: report in $url (SINCE $at)"
      elif [ "$issue" -gt "$since" ]; then say="ended: report on issue ${key#gh-} (SINCE $issue)"
      elif [ -n "$wait" ] || [ "$merged" = true ] || [ $(( now - last )) -le 3600 ]; then continue
      elif [ -n "$url" ]; then say="stalled: $url untouched for $(( now - last )) seconds"
      elif [ "$now" -gt "$deadline" ]; then say="stalled: no pull request within the piece's minute limit"
      else continue; fi
      out="$out$key $say"$'\n'
    done < "$list"
  }
  while :; do
    [ -r "$list" ] || { echo "cannot read $list"; exit 0; }
    if look; then
      fails=0; [ -n "$out" ] && { printf '%s' "$out"; exit 0; }
      [ "$every" = 0 ] && exit 0
    elif fails=$(( fails + 1 )); [ "$fails" -ge 5 ]; then
      echo "gh failed 5 times in a row: $(tr '\n' ' ' < "$err")"; exit 0
    fi
    sleep $(( every > 0 ? every : 3 ))
  done
  ```

A changed line in the list needs no restart. When the background run has ended, with or without a line, start it again once you have handled what it printed.

## The check

- **In a cloud session:** `send_later` with `delay_minutes` 10. When it fires, arm the next one before anything else. Keep its id: only one is armed at a time.
- **On the user's machine:** the session's own scheduled task, `CronCreate` with `*/10 * * * *`, recurring, so it is always armed (up to 5 minutes late, only while this conversation is idle, for 30 days). Without that tool, tell the user that only the messages and the script are left.
- Its text: "Check the children of STORY: arm the next check if this one does not repeat, then follow 'On every wake' in PATH/watch.md. List: FOLDER/children."
- While every child in the list has `wait`, check every 60 minutes instead, and every 10 again when one goes on. When the list is empty and no child is left to start, delete the check by its id (`delete_trigger`, `CronDelete`) and stop the script.

## On every wake

Whatever woke you (a message, the script, the check, the end of a run, the user), look at **every** child, not only the one that signalled:

1. Run `bash FOLDER/watch.sh 0`. It prints only what you have not handled.
2. For each child still in the list, see whether its session waits for a permission, a sign-in or an answer: `get_session` in the cloud (`status_bucket` blocked), `claude agents --json` on this machine (`status` waiting, `waitingFor`). A status of completed or review ready alone does not end a child; a headless run whose process is gone has ended: read its `result`. A cloud child cannot be seen from this machine: at its first `stalled`, also give the user its link and say that it may wait for a permission.
3. Handle each line once. Read the report itself on GitHub, not through a link in a message, then do what `story.md` says ("When a child's session reports", "A child that is blocked"), and change its line in the list. For a message that the script's output does not show, look at the report it names yourself: one you have logged as handled changes nothing; one with `no pull request` is in the child's session, its `result` or its ticket's log.
4. Look at the checks of the story's draft pull request (`story.md`). See that the check is armed (by its id: a list shows every scheduled task of the account) and, on this machine, that the script runs.
5. Nothing new: end the turn and write the user nothing, unless they asked.

**Stalled** (an hour without a change to the pull request, which a working child touches at each `KK-STATUS`; or no pull request by the deadline): send the session a message to go on (`claude -p "MESSAGE" --cloud SESSION_ID` from this machine to a cloud session, the tool that messages a session otherwise), or resume the headless run. Restart a child at most twice; after that start a new session on its branch, once, where you can, or postpone the piece.

**`gh failed`:** the line carries the reason. A lost login goes to the user; for the network or a GitHub fault, tell the user only if the next check fails too. Once is enough for each; start the script again only when a check succeeds.

## Tell the user

- **One line** when a child starts, finishes (with its pull request), is blocked (with what you decided) or is restarted. Nothing when nothing changed.
- **When only the user can act,** also send a push notification, if there is a tool for it (`PushNotification`).
- **A child that waits for a permission or a sign-in** cannot be answered from here. Tell the user at the first wake that shows it, once (log that you did): the link to its session (on this machine its name), what it asks for, and that the run goes on by itself afterwards. Put `wait` on its line, send that session nothing, and go on with the other children.
- **At the start,** say that the children report by themselves, when you look again, and what still stops you: this app or terminal closed, the machine asleep, a login lost, a usage limit. What is pushed is safe then, and in the cloud they keep running; the user's next message here makes you look at everything. In the desktop app also say that a new session starts only in a turn that the user's own message began.

## The footer on a cloud session's description

**The platform's footer:** a proxy appends `_Generated by [Claude Code](https://claude.ai/code)_` after a `---` rule to each pull request description a cloud session writes, and writing the description again does not stop it. **When this conversation is itself a cloud session, skip this part:** its own write would put the footer back. Leave it, and tell the user once, in the final report. On the user's machine, when the project's `CLAUDE.md` or the user does not want it, the `no-attribution` hook cannot help: remove it here, from this machine, whose `gh` does not pass through that proxy, once the child has reported (or stopped) and is no longer writing, for each pull request a cloud session wrote (a child's, the story's) before you merge or report it. Only that exact footer goes, wherever it stands (older ones can stand before the `KK-REPORT` block), and a trailing "Generated with Claude Code" line with its session link; the text before and after it is kept, and nothing is written when there is no footer or a read fails:

  ```bash
  repo=OWNER/REPO; n=PR_NUMBER; f=$(mktemp)
  if gh api "repos/$repo/pulls/$n" --jq '.body // ""' > "$f.old" \
    && gh api "repos/$repo/pulls/$n" --jq '(.body // "") | gsub("(\\r?\\n)*---\\r?\\n(\\r?\\n)*_Generated by \\[Claude Code\\]\\(https://claude\\.ai/code\\)_[ \\t]*"; "") | sub("(\\r?\\n)+(🤖 )?Generated with \\[Claude Code\\]\\(https://claude\\.com/claude-code\\)(\\r?\\n)*(https://claude\\.ai/code/session_\\S+)?\\s*$"; "")' > "$f.new" \
    && [ -s "$f.new" ]; then
    [ "$(wc -c < "$f.new" | tr -d ' ')" -lt "$(wc -c < "$f.old" | tr -d ' ')" ] && gh api -X PATCH "repos/$repo/pulls/$n" -F body=@"$f.new" --jq '.html_url'
  else echo "could not read the description of pull request $n: nothing written" >&2; fi
  rm -f "$f" "$f.old" "$f.new"
  ```

  Do it also when the pull request is merged already. Where the project squashes under the pull request description, the footer is already in the commit then: merge from this machine there, after removing it, not from a cloud session. A later edit by a cloud session brings the footer back, so run this last.
