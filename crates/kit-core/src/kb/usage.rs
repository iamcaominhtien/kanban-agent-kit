//! `kb help WORD` and `kb COMMAND --help`: the arguments of a command with one example, for the
//! moment a command's name is not enough. The list of all commands is `kb help`.

/// (words this entry answers to, text).
pub const USAGE: &[(&str, &str)] = &[
    (
        "list search show",
        "kb list [PROJECT] [--status S] [--type T] [--priority P] [--q WORDS] [--limit N] [--offset N] [--all]\n\
kb show KEY [--only desc,ac,tasks,tests,comments,log,links] [--json | --full]\n\
kb search WORDS [--project P] [--scope space|all|tickets]\n\
Example: kb list TST --status in-progress --q login",
    ),
    (
        "new edit status start finish rm ticket",
        "kb new PROJECT \"title\" [--type bug|feature|task|chore|story] [--priority low|medium|high|critical]\n\
       [--desc TEXT | --file F] [--ac \"text\" ...] [--parent KEY] [--tag T ...]\n\
kb edit KEY [--title T] [--priority P] [--status S] [--desc TEXT | --file F | --append-desc TEXT]\n\
        [--tags a,b] [--clear due,start,assignee]\n\
kb start KEY | kb finish KEY (review) | kb status KEY STATUS (done needs --force: the user closes tickets)\n\
kb rm KEY --yes\n\
Example: kb new TST \"Redesign login\" --priority high --ac \"form validates\" --ac \"error shown\"",
    ),
    (
        "rel pend reopen resume relation link block",
        "kb rel KEY block|unblock|link|unlink TARGET [--type relates_to|causes|caused_by|duplicates|duplicated_by]\n\
        (KEY waits until TARGET is done)\n\
kb rel KEY doc|undoc PAGE            link or unlink a Docs page (PAGE is an id or a title with --project)\n\
kb pend KEY (--ticket T | --person MEMBER | --party TEXT) [--note N]    kb resume KEY    kb reopen KEY\n\
Example: kb rel TST-3 block TST-2",
    ),
    (
        "comment log ac task test items criterion",
        "kb comment KEY add \"text\" [--role R]          kb log KEY add \"text\" [--kind investigation|fix_attempt|root_cause|blocked|resolved] [--pin]\n\
kb ac KEY add \"text\" [\"more\" ...]           kb task KEY add \"text\"       (several texts: add each in quotes)\n\
kb ac KEY N done|open|rm [--is TEXT]         N is the number `kb show KEY` prints (or the id `add` printed)\n\
kb comment|log KEY N edit \"new text\"         kb log KEY N rm --yes\n\
kb test KEY add \"title\" [--steps T] [--expected T]\n\
kb test KEY TC-n run pass|fail [--proof T | --file F] [--attach FILE ...] [--role executor|tester]\n\
kb test KEY TC-n edit [--attach FILE ...] [--data-file FILE ...] [--expected-file FILE ...]   evidence files; they are added to the files the case has\n\
Text from a file or stdin: --file F, or `-` as the text (not inside a batch).\n\
Example: kb test KAK-6 TC-12 run pass --proof \"cargo test: 54 passed\"",
    ),
    (
        "doc docs page pages",
        "kb docs [PROJECT]                                the page tree         kb doc PAGE [--section S | --block ID] [--outline] [--blocks] [--full]\n\
kb doc new PROJECT \"title\" [--text T | --file F | --template ID] [--parent PAGE]\n\
kb doc edit PAGE (--section S | --find \"exact text\" | --block ID) [--mode replace|append|prepend|before|after|delete|attrs]\n\
             (--text T | --file F | --attrs '{\"align\":\"center\"}') [--base N]      one part, never the whole page\n\
kb doc update PAGE --base N (--text T | --file F)       the whole page (you must name the version you read)\n\
kb doc comment PAGE --quote \"exact words of one paragraph\" --text T     (without --quote: a comment on the page)\n\
kb doc comments PAGE    kb doc reply THREAD --text T [--as NAME]    kb doc resolve|reopen THREAD\n\
kb doc move|copy|rm|restore|versions|import ...    PAGE is an id, or a title with --project\n\
Formatting (highlight ==text==, callouts `> [!WARNING]`, tables, pictures) is in the board's guide: read it before writing a page:\n\
  kb call docs_read '{\"action\":\"docs_guide\"}'\n\
Example: kb doc edit \"Login design\" --project TST --section Risks --mode append --text \"- rate limiting\"",
    ),
    (
        "diagram sketch canvas drawing drawings upload attach picture file image",
        "kb diagram new PROJECT FILE.drawio --title T [--summary S]    kb diagram save ID FILE.drawio --base N\n\
kb diagram show ID --path OUT.drawio [--force]                kb diagram rm ID --yes | restore ID    kb diagrams [PROJECT]\n\
  The answer has a line like [Name](diagram:dg_...): put it on a line of its own in a page. A diagram is a .drawio\n\
  file (XML): read the guide first: kb call docs_read '{\"action\":\"diagram_guide\"}'\n\
kb sketch new FILE.png --title T --owner-kind doc|ticket --owner ID    kb sketch show ID --path DIR    kb sketches\n\
kb canvas new FOLDER --owner-kind doc|ticket|idea --owner ID    (FOLDER has an index.html, or frame folders each with one)\n\
kb canvases [PROJECT | --all]    kb canvas show ID [--frame F] [--path DIR [--force]]\n\
kb canvas comment ID TEXT [--thread T] [--frame F] [--at POS] [--as NAME]\n\
kb canvas design-system ID [--section all|tokens|components|catalog]\n\
kb canvas design-system-set ID (JSON | --file F | -)\n\
kb upload FILE (--page PAGE | --ticket KEY) [--alt T]      kb attach KEY FILE [--no-post]\n\
Files must exist where the board runs and not sit under a hidden (dot) folder.\n\
Example: kb diagram new TST flow.drawio --title \"Login flow\"",
    ),
    (
        "stream streams subscribe unsubscribe flush listen",
        "kb stream status (canvas|doc) ID [--project P]                     delivery mode, pending count and subscribers\n\
kb stream listen (canvas|doc) ID [--as NAME] [--session ID]       subscribe and wait in one call (run in background)\n\
kb stream subscribe (canvas|doc) ID [--as NAME] [--session ID]     returns subscriber id (cs_...; works in batch)\n\
kb stream wait (canvas|doc) ID SUB_ID [--timeout S]                long-poll for comments (default 0 = wait forever)\n\
kb stream mode (canvas|doc) ID batch|realtime                      switch between queued batch and realtime delivery\n\
kb stream flush (canvas|doc) ID [--sub SUB_ID]                     send queued batch comments to watching AIs\n\
kb stream state (canvas|doc) ID SUB_ID listening|working           update subscriber status\n\
kb stream unsubscribe (canvas|doc) ID SUB_ID                       disconnect subscriber\n\
Commands that change a page or canvas print the `listen` command to run. Stop listening when it returns disconnected (do_not_reconnect). Reply via `kb canvas comment ID TEXT --thread T --as NAME` or `kb doc reply T TEXT --as NAME`.\n\
Example: kb stream listen doc 3f2a... --as Claude",
    ),
    (
        "schedule knowledge project member branch wait workspace",
        "kb schedule list [PROJECT] | get ID | new KEY --fields '{json}' | edit ID --fields '{json}' | pause|resume|run|rm ID    (kb tool ai_schedules)\n\
kb knowledge index|search WORDS|read DOC|memory|remember TEXT|forget NOTE  [--project P]\n\
kb project new NAME PREFIX [--color #rrggbb]    kb project edit PROJECT [--name N --repo-path P ...]\n\
kb member add PROJECT NAME    kb member rm PROJECT MEMBER --yes\n\
kb branch KEY add NAME [--from B --pr URL]|update NAME ...|rm NAME --yes|checkout NAME    kb workspace KEY    kb wait [PROJECT] [--since N]\n\
Example: kb knowledge search login --project TST",
    ),
    (
        "batch many sequential parallel",
        "kb batch - <<'EOF' ... EOF   for steps where a later one needs an earlier one's output: one call, no file\n\
(quote EOF so the shell leaves $T alone; `kb batch FILE` reads the lines from a file).\n\
One command per line without the leading `kb`; # starts a comment. `NAME = new ...` keeps the line's value\n\
(the new key, an item id, a TC code) in $NAME; $last is the previous line's value; \\$ is a literal dollar.\n\
`---parallel` starts a group whose lines run at once (--parallel N, 1 to 16, default 4); `---` ends it. In it no line\n\
defines a variable, reads $last or writes to a ticket another line writes to; variables defined before are fine.\n\
The first error stops the batch and prints the lines not run (--keep-going goes on); nothing is rolled back.\n\
--dry-run prints what would be called. A line cannot read stdin (`-`): use --file F.\n\
Example (the lines inside the heredoc):\n\
  T = new TST \"Fix login\" --ac \"form validates\"\n\
  log $T add \"started\"\n\
  ac $T 1 done\n\
  finish $T",
    ),
    (
        "call tool tools doctor json timeout",
        "kb call TOOL '{json}'    any tool of the board, any arguments (kb tools lists them; kb tool NAME shows the arguments)\n\
kb doctor                which port, which board version, whether the tool list is the one this kit knows\n\
--json compact JSON, --full the raw answer, --timeout SECONDS (default 120), --dry-run prints the call.\n\
Example: kb call docs_read '{\"action\":\"list\",\"project_id\":\"<uuid from kb projects>\"}'",
    ),
];

/// The usage entries that answer to `word`, joined, or `None`.
pub fn for_word(word: &str) -> Option<String> {
    let w = word.to_ascii_lowercase();
    let hits: Vec<&str> = USAGE
        .iter()
        .filter(|(tags, _)| tags.split(' ').any(|t| t == w))
        .map(|(_, text)| *text)
        .collect();
    if hits.is_empty() {
        None
    } else {
        Some(hits.join("\n"))
    }
}
