# Status

Both programs are written and work on macOS 27.2 with a Logitech G703,
started by hand from a terminal. The user has checked: the feel of the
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
    src/status.rs         status socket, both ends
    src/shortcuts.rs      mouse buttons used by macOS shortcuts
    src/sys.rs            macOS calls, all unsafe code
    man/                  what the programs do, in detail
    zsh/_mvibesctl        completion for zsh; repeats the settings
    install.sh            build, sign, install, start through launchd
    uninstall.sh          undo that
    mvibesd.plist         the LaunchAgent, a template for install.sh

## Not tested yet

Keep a trackpad at hand, and `pkill mvibesd` ready in a terminal. The
grant for Accessibility belongs to the application that mvibesd is
started from.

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

## Next

1. Run `install.sh` for real. It and `uninstall.sh` were tried only in
   a temporary home directory with fake launchctl, security and
   codesign. To see: the permission under launchd, whether it survives
   an upgrade with the `mvibes` certificate, and start at login. The
   user creates the certificate and runs the scripts. For now the user
   prefers `install.sh -m`, which starts nothing and needs no
   certificate; it too was tried only in a temporary home directory.
2. A Homebrew formula with a `service` block, in the user's own tap.
   Needs a public repository first; not urgent with a single user.
3. The SwiftUI application.

## Known limits

- A button remapped to another button clicks but does not drag.
- If macOS switches the tap off for being slow, or the permission is
  withdrawn, while a remapped button is held, the button it stands for
  stays down until it is pressed again.
- Bad usage is reported in clap's words (`error: ...`), not as
  `progname: message`.
