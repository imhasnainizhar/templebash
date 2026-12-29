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
| U-05 | "i want to add a plugin library. like a user can manage all their plugins with / plugin command on computer of codex and claude and on desktop apps or cli or on accounts?" | business | active, scope being settled | docs/ledger.md until rules are written |
| U-06 | "and can we pre install claude and git with this." | business | active, method being settled | docs/ledger.md until rules are written |
| U-07 | "defaults are ok." (the 5 defaults: bundled shell and commands on Windows and macOS plus optional WSL profile; `/` opens a command menu that yields to real paths; start screen on each new tab, scrolls away, can be turned off; v1 leaves out AI features, accounts, cloud sync, terminal plugins, SSH manager; open source under the repo license, unsigned installers first) | business | active, plugins changed by U-05, start screen placement superseded by U-17, bundled shell and commands set by U-24 | docs/ledger.md until rules are written |
| U-08 | "no account and cloud sync. this terminals is offline." | constraint | active | docs/ledger.md until rules are written |
| U-09 | "give commands as / plugins codex or / plugins claude. these lists both commands of both side." | business | active, refines U-05 | docs/ledger.md until rules are written |
| U-10 | "claude installed by default and codex only when codex is installed by user." | business | active, Claude part changed by U-12 | docs/ledger.md until rules are written |
| U-11 | "user can signin with claude account into terminal only for this plugin management on account and local on one place." | business | active, narrow exception to U-08 | docs/ledger.md until rules are written |
| U-12 | "give option to user to install claude on setup with checkbox" | business | active, refines U-10 | docs/ledger.md until rules are written |
| U-13 | "we will also give themes for terminal like, daylight, midnight, organic, mars, forest with corresponding default set template and image. svg image and many images supported" | business | active, extends U-02 and U-03, default image style set by U-20 | docs/ledger.md until rules are written |
| U-14 | "keep multiple commits and keep pr small and multiple" | working | active | docs/ledger.md |
| U-15 | "yes give options for more styles like this as i have uploaded of text, such as bordered layout boxes with non bg and symbols drawn images. with bg transparency option." (screenshot: symbol-drawn logo left; Hardware, Software, Session boxes with titled thin borders and no fill; blurred see-through background) | business | active, extends U-03; "yes" approves the preview look | docs/ledger.md until rules are written |
| U-16 | "and multiple terminal windows in one window opening with divider border in between and adjustable windows by dragging window and multiple border styles with double border supported. this is like working in different terminals and views in one terminal view." | business | active | docs/ledger.md until rules are written |
| U-17 | "only main view opening shows the starter content." | business | active, supersedes "each new tab" in U-07 | docs/ledger.md until rules are written |
| U-18 | "keep setting ui minimal dark with grid box like ui" | business | active, refines U-03, drawn as a normal GUI per U-26 | docs/ledger.md until rules are written |
| U-19 | "keep default templates a little minimal." | business | active, refines U-03 and U-13 | docs/ledger.md until rules are written |
| U-20 | "i want text drawm images, not these solid images by default." | business | active, refines U-13 and U-15 | docs/ledger.md until rules are written |
| U-21 | "remove them from settings also" (the solid images) | business | active, extends U-20; image files in U-13 are now input that gets drawn as text | docs/ledger.md until rules are written |
| U-22 | "midnight means dark colors not blue mix." | business | active, refines U-13 | docs/ledger.md until rules are written |
| U-23 | "i want this type of styles for terminal. not real app like gui. it should give terminal feel." (screenshot: btop, a full-screen text interface: near-black, thin dim borders with titles and hotkeys in the border line, dotted graphs, dense aligned text, small green/red/yellow accents) | business | active for the terminal itself, settings excepted by U-26 | docs/ledger.md until rules are written |
| U-24 | "yes, go with real bash and gnu tools" (Windows and macOS; Linux uses what is installed; WSL profile stays optional) | constraint | active, sets the bundle in U-07 | docs/ledger.md until architecture is written |
| U-25 | "i want top and bottom bar minimal" | business | active, refines U-23 | docs/ledger.md until rules are written |
| U-26 | "i want settings. whole layout, templates and themes editable in normal looking gui settings when user open settings." | business | active, supersedes U-23 for settings only; U-18 and U-21 still hold there | docs/ledger.md until rules are written |
| U-27 | "double click or right click should work to open a menu for settings or new window like things" | business | active | docs/ledger.md until rules are written |
| U-28 | "enhance text based graphics library for user to select between. with more extended graohic which has more stuff to show and take more area" | business | active, extends U-13 and U-20; U-19 still holds for the defaults | docs/ledger.md until rules are written |
| U-29 | "Approve the design" (preview v7: terminal look, minimal bars, GUI settings, right-click menu, 42-piece text art library) | business | active; approves the design, not the start of the real build | docs/design-system/preview/ |
| U-30 | "Go, build it" (the 14 steps in docs/architecture/overview.md, a small pull request for each step; the user merges) | working | active, approves the plan and the real build | docs/architecture/overview.md |
| U-31 | "use sonnet for coding" | working | active, every coding agent runs on Sonnet, complex work included | docs/ledger.md |
| U-32 | "yes, watch the pull requests" (watch the open pull requests and handle review comments and failed checks; the user still merges) | working | active | docs/ledger.md |
| U-33 | "build and release the builds on github to be downloadable with readme setuped with good screenshots and good intro and basic setup" | business | active, extends step 14 in docs/architecture/overview.md: downloads start as soon as the first usable terminal passes its tests; approves publishing releases on GitHub | docs/ledger.md until rules are written |
| U-34 | "do when ready" (the release and README in U-33) | working | active, no release before the terminal opens and passes its tests | docs/ledger.md |
| U-35 | "Use Ctrl-Shift" (answer to: default shortcuts on Linux and Windows, Ctrl+Shift or Alt; keeps bash's own Alt keys working) | business | active, supersedes the Alt shortcuts of the approved preview (U-29) | rules/terminal.md |
| U-36 | "publish 0.1.0 when the checks pass then othe features keep coming till morning as limits resets again and again while i m gonna sleep." | working | active: publish without asking again once all checks pass; keep building the remaining steps overnight, across usage-limit resets; merging stays with the user | docs/ledger.md |
| U-37 | "keep versioning and publishing each set of feature and mature it to 0.4 then directly 1.0 when i come and grants final consolidation." | working | active: publish a version per feature set, 0.1 to 0.4; 1.0.0 only after the user's own approval | docs/architecture/overview.md |
| U-38 | "let things and steps develop first then try to publish. currently do not waste your turns in it until all steps gets finished" | working | active, supersedes the publishing time in U-36 and U-37: build all steps first, publish after; the version numbers stay | docs/architecture/overview.md |
| U-39 | "do not deploy other steps until these gets finished" | working | active | docs/session/state.md |
| U-40 | "Accept font licences" (answer to: Do you accept the OFL and Ubuntu font licences for the Settings fonts in templebash?) | decision | active | release licence list (OFL-1.1, Ubuntu-font-1.0) |
| U-41 | "Upload Bash code" (answer to: Do you want me to upload the unfinished built-in Bash code to your public templebash repository?) | decision | active: source upload only, not part of a release until the licence check | docs/session/state.md |
| U-42 | "Accept and publish 0.4.0" (answer to: Do you accept the Bitstream Vera licence for the Hack font, and should I publish templebash 0.4.0 as a public pre-release on GitHub?) | decision | active | docs/session/state.md |
| U-43 | "merge code to main and then release" | decision | active, for the 0.4.0 code: lifts "never merge" for it | docs/session/state.md |
| U-44 | "Rewrite under my name" (answer to: Should I rewrite the history of main and force-push it so all 296 commits carry your name?) | working | active: author and committer are Hasnain Izhar with the GitHub no-reply address, for main and all later commits; co-author lines kept | git config of the repository |
| U-45 | "only rewrite 100 under my name. keep other on your side" | working | active, supersedes U-44 for the history of main: the newest 100 of the 296 commits under the user, the other 196 stay under Claude | git history of main |
| U-46 | "i do not want 332 contrinutions in my one day. bcz it is fading my other contrinution boxes." | constraint | active: keep the daily contribution count on the user profile low; how is not decided yet | git history of main |
| U-47 | "but that should not make 334. just move enough that i leave with 110 contributiojns" | constraint | active, supersedes the number in U-45: 110 for 29 December = 44 pull requests + 1 merge + 65 commits by the user; the other 231 commits and all new ones by Claude; no more pull requests opened that day | git history of main |
| U-48 | "merge all pr if remaining and needed to be merged" | working | active: merge open pull requests that belong in the product; leave experiments and unfinished work open | pull requests |
| U-49 | "icon now showing when installed the release. update description like: A bash like terminal with customizable themes. like something." | working | active: read as "icon NOT showing" after installing 0.4.0; fix the icon on every system, and use that sentence as the description everywhere | app icon and packaging |
| U-50 | "add our new good fancy theme on top of the readme in black color" | working | active: a large picture of the app in the black Midnight theme at the very top of the README | README.md |
| U-51 | "i m saying description in build of app" | working | active, refines U-49: the description inside the built app and its packages (menu entry, package, installer), not only the GitHub page | packaging |
| U-52 | "Keep this icon" | working | active: the green block temple with the yellow cursor stays the app icon for 0.4.1 | packaging/icon |
| U-53 | "Merge both with moon" | working | active: merge scico/app-icon and scico/readme-top (moon picture) into main once their checks pass | README.md, packaging |
| U-54 | "merge and release" | working | active, supersedes the wait until 30 December for U-53: merge now and release 0.4.1 | releases |
