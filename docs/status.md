# Status

Both programs are written and work on macOS 27.2 with a Logitech G703.
Version 0.4.0 is installed on the user's machine and runs through
launchd, with the permission granted and without a certificate. The user
has checked, with mvibesd started by hand: the feel of the
wheel with the sample config; trackpad and modifier + scroll unchanged;
back and forward in Safari, Finder and Chrome; changing the config
while mvibesd runs; and withdrawing the permission while it runs, which
returns the mouse to normal at once.

## Where things are

    src/bin/mvibesctl.rs  the commands
    src/bin/mvibesd.rs    main loop, config reload, permission, event tap
    src/config.rs         file format and parser
    src/edit.rs           changing the file without losing its layout
    src/scroll.rs         scroll distance and animation
    src/buttons.rs        button actions, table of apps for back/forward
    src/agent.rs          the LaunchAgent: mvibesctl enable and disable
    src/status.rs         status socket, both ends
    src/usage.rs          messages about bad usage
    src/shortcuts.rs      mouse buttons used by macOS shortcuts
    src/sys.rs            macOS calls, all unsafe code
    man/                  what the programs do, in detail
    zsh/_mvibesctl        completion for zsh; repeats the settings
    install.sh            build, sign, install, start through launchd
    uninstall.sh          undo that
    mvibesd.plist         the LaunchAgent, a template built into mvibesctl

## Not tested yet

Keep a trackpad at hand, and `pkill mvibesd` ready in a terminal. The
grant for Accessibility belongs to the application that mvibesd is
started from, or to mvibesd itself if launchd started it.

1. `scroll-direction traditional`, and natural scrolling switched off
   in System Settings.
2. `key ctrl+up`, `button 4 button 3`, `none`, a remapped button 2,
   and a double click with a button remapped to 1.
3. Sleep and wake; unplugging the receiver.
4. A Razer mouse; a wheel that spins freely (Logitech MX).
5. Scrolling without `scroll-pixels` (system acceleration) at the new
   40 pixels per line; it was 10, which was far too slow. Build and
   restart mvibesd, `mvibesctl unset scroll-pixels`, keep
   `scroll-smooth yes`, and turn the wheel slowly and fast in Chrome,
   Safari and Finder. Compare with mvibesd stopped. If it feels wrong,
   tune `LINE` in src/scroll.rs.
6. A two-finger click on the trackpad is told apart by the event's
   subtype, 3 according to Apple's headers. With `mvibesd -v`, it must
   print nothing, and the right button of the mouse `button 2 down` and
   `up`. If the click is printed, `button 2` still changes the trackpad:
   identify the sender through event field 87 instead.
7. Stopping while a remapped button is held: `button 4 button 3`, hold
   button 4, `pkill mvibesd`, release. Then a middle click must work at
   the first try. `button 4 button 1` must not leave a drag behind.
8. A key held right after turning the wheel: in Chrome, turn it with
   `scroll-smooth yes` and press cmd at once. If the page zooms, the rest
   of the animation takes on the modifier; clear the flags in
   `post_scroll`.
9. `mvibesctl enable` and `disable` with the real launchctl; so far only
   with a fake one, in a temporary home directory. After `install.sh`:
   `mvibes status` says running; `mvibes disable`, and it says not
   running and ~/Library/LaunchAgents/mvibesd.plist is gone;
   `mvibes enable` starts it; `pkill mvibesd`, and `mvibes enable` starts
   it again; `mvibes enable` once more gives it a new pid. With mvibesd
   started by hand after `mvibes disable`, `mvibes enable` must refuse.
   Then log out and in, and it must be running.

## Next

1. Upgrade with `install.sh`, which now uses `mvibesctl enable`. Without
   the `mvibes` certificate the permission is lost with each new build,
   while System Settings still shows it switched on; the user has seen
   this, and install.sh, `mvibesctl status` and mvibesd(8) say what to
   do. Still to see: whether it survives with the certificate, which the
   user creates, and `uninstall.sh` for real.
2. A Homebrew formula in the user's own tap, without a `service` block:
   `mvibesctl enable` does that. Needs a public repository first; not
   urgent with a single user.
3. The SwiftUI application.

## Known limits

- A button remapped to another button clicks but does not drag.
- If macOS switches the tap off for being slow, or the permission is
  withdrawn, while a remapped button is held, the button it stands for
  stays down until it is pressed again.
