# Scico rules ledger

Every rule, preference, constraint and decision the user stated, verbatim, in the order they said it.
Append-only: a changed rule gets a new row, and the old row's status becomes `superseded by U-xx`.
Kinds: business (filed where the project keeps its business rules), working (how we work; coding rules go to .claude/rules/ or .agent/rules/ when
the project uses them), constraint (scope, limits).

| id | said (verbatim) | kind | status | lives in |
|---|---|---|---|---|
| U-01 | "i want a full terminal with linux working commands for linux, windows and macos. commands will be exact like linux." | business | active | docs/ledger.md until rules are written |
| U-02 | "all features and settings like animated cursor and slash and cursor features and theme settings." | business | active | docs/ledger.md until rules are written |
| U-03 | "on settings, give a gui tab where user can add image, select template and layout for starting decorations and select different texts and different text box layouts. choose between responsive, max width and stack image and text on column centered or left aligned on small terminal window." | business | active | docs/ledger.md until rules are written |
| U-04 | "i want to use rust as main tech stack." | constraint | active | docs/ledger.md until architecture is written |
