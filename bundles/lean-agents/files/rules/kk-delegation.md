# Work that floods the context

Most work stays in this conversation. Hand work to a subagent only when its output is large and you need only the conclusion, or when it needs a second pair of eyes that did not build it.

Signs the output will be large:
- A command that is noisy by nature: a whole test suite, a full build, a long log.
- A search where you cannot name the files in advance and expect to read many.
- A review of finished work, or a test run that must not trust the builder.

A cheaper way first, when you only need to filter: run the command with its output sent to a file, then read only the end or the lines that match. This costs nothing to start. A subagent earns its start-up cost when the result needs judgment, not only filtering.

When it fits: `kk-test-runner` runs a suite and reports only failures; `Explore` or `kk-explorer` searches wide and reports the answer with file and line; `kk-advisor` reviews a plan or a result; `kk-tester-writer` and `kk-tester-execute` write and re-run test cases. How to brief one and check what comes back: the `kk-delegate` skill.
