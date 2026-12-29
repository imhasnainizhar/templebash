Rev: 3 | Updated: 2026-12-29

# Terminal window (U-02, U-16, U-17, U-23, U-25, U-27)

- BH-term-01 Everything except Settings and the right-click menu is drawn as text on the character grid, with thin borders and no app-like widgets.
- BH-term-02 The top bar shows only tab names. The bottom bar shows only the current folder and `/ commands`.
- BR-term-03 A tab can be split right and down, repeatedly. Each view has its own shell; closing one leaves the others running.
- BH-term-04 Dragging a divider resizes both sides. A view never gets smaller than 20 columns by 4 rows. ASSUMED 2026-12-28
- BH-term-05 Divider and border styles: single, double, rounded, heavy, dashed, none.
- BR-term-06 When the shell in a view exits, that view closes; when the last view closes, the window closes. ASSUMED 2026-12-28
- BR-term-07 Closing a view that is running a program asks first. ASSUMED 2026-12-28
- BH-term-08 The cursor's shape, blink, colour and movement animation can be chosen. Animation is off when the system asks for reduced motion.
- BH-term-09 `/` typed first on an empty prompt opens the command menu. If the text goes on as a real path (`/usr/bin/ls`), it goes to the shell unchanged. Enter runs a menu command only when two or more letters were typed, or the entry was chosen with the arrow keys or mouse, and the text is not an existing path. Typed letters count only when they are the start of the command name: `/et` never runs `/zoom reset`. Tab belongs to the shell until the arrow keys pick an entry; `/c` alone goes to the shell. ASSUMED 2026-12-28
- BR-term-10 `/` never opens the menu while a program such as vim is running.
- BH-term-11 Right-click, double-click on empty space, long press on touch, or Shift+F10 opens the menu: copy, paste, new window, new tab, splits, close, commands, theme, plugins, settings.
- BH-term-12 Double-click on a word selects it.
- BR-term-13 If a running program uses the mouse, clicks go to the program; Shift+right-click opens the templebash menu. ASSUMED 2026-12-28
- BR-term-14 Pasting text that contains a line break, one at the very end included, into a shell without paste protection asks first. ASSUMED 2026-12-28
- BH-term-15 Window transparency and blur are options. "Keep text readable" is on by default and limits how see-through the window gets. Blur appears only where the system supports it.
- BR-term-16 No default shortcut takes a key that bash uses for editing a command. templebash uses Ctrl+Shift on Linux and Windows and Command on macOS.
