Rev: 7 | Updated: 2027-01-01

# Plugins (U-05, U-06, U-08 to U-12, U-32, U-33, U-37, U-43, U-45, U-47)

- BH-plug-01 `/plugins <agent>` lists that agent's plugins and the actions for them; `/plugins` shows every installed agent that has plugins.
- BR-plug-02 An agent other than Claude Code appears only when the user has installed it (rules/agents.md).
- BH-plug-03 On this computer the user can add, remove, turn on, turn off and update Claude plugins, and add, remove, turn on and turn off Codex plugins.
- BH-plug-04 Plugins that belong to the Claude account are listed and marked as such. "Manage" opens Anthropic's page for them in the browser, because they can only be changed there.
- BR-plug-05 Signing in runs Claude Code's own sign-in. templebash never sees, stores or sends the user's password or token.
- BR-plug-06 The sign-in is Claude Code's own, so it also signs in Claude Code on this computer; the screen says so before starting.
- BR-plug-07 Every change shows its result: done, or the tool's own error text. A failed change is never shown as done.
- BR-plug-08 Removing a plugin asks first. ASSUMED 2026-12-28
- BH-plug-09 `/plugins`, `/plugins claude` and `/plugins codex` turn the view they were typed in into an interactive plugin screen, drawn as terminal text. No window, tab or Settings page opens.
- BH-plug-10 Everything in this file can be done on that screen, with the keyboard alone or the mouse. Its keys are shown on the screen.
- BR-plug-11 Leaving the screen gives back the same shell, with its text, folder and running jobs as they were. Other views keep working meanwhile.
- BH-plug-12 The library lists every plugin of every added marketplace, with no cap. Search covers all marketplaces at once by name and description.
- BH-plug-13 Opening a plugin shows its full description, marketplace, version when known, whether it is installed, and the actions for it.
- BH-plug-14 Marketplaces can be listed, added, updated and removed on the screen.
- BR-plug-15 Settings has no plugin page; the plugin screen is the one place. ASSUMED 2026-12-30
- BR-plug-16 Only one plugin or MCP change runs at a time in the whole app. Starting a second one, from any screen, says that a change is still running and starts nothing. ASSUMED 2026-12-30 Once a change is made, checking its result no longer counts as running. (U-128)
- BR-plug-17 Closing a view, tab or window while its change is running asks first, and the question names the change. If the shell in that view ends by itself meanwhile, the view stays until the change is done and the user leaves the screen. ASSUMED 2026-12-30
- BH-plug-18 The tabs are Installed, Discover, Marketplaces, in that order. The screen opens on Installed. (U-43)
- BH-plug-19 Adding a plugin first shows the agents it can be added to. The user moves through them and ticks one or more; nothing is added until at least one is ticked and confirmed. Only agents that offer the same plugin from the same marketplace can be ticked together; the others are not offered. (U-45)
- BR-plug-20 When a change covers several agents, each agent's own result is shown. One failing does not stop or hide the others. ASSUMED 2026-12-30
- BR-plug-21 A change never waits for a list that is being read. The screen counts its seconds. Cancel stops the change and leaves the lists being read. After the change, also a failed or cancelled one, the lists of the agents it covered are read again at once, without waiting for the lists of other agents. (U-128) ASSUMED 2027-01-01
