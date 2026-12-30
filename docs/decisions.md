# Decisions

One entry per decision, newest last. Each says what was decided and
why. To change a decision, add a new entry that replaces it; do not
edit old ones.

## 2026-12-29: Rust, CLI first, FreeBSD style

A command-line tool written in Rust, with code kept simple in the
manner of the FreeBSD base system. Why: the goal is a tool that is
easy to read, audit and maintain, not a feature race with the paid
GUI tools.

## 2026-12-29: Repository in English, conversation in Portuguese

Code, comments, docs and commits are in English, so the project can
be read and contributed to by anyone. Discussion happens in
Portuguese.

## 2026-12-29: Dependencies judged by trust, not count

Crates are fine (clap included) when they make our code simpler.
The concern is supply-chain risk, not dependency count: prefer
widely used crates with known maintainers and small dependency trees,
and commit `Cargo.lock`. Why: hand-rolled replacements cost
readability, which is the thing this project values most.

## 2026-12-29: Scope of version 1

In:
- mouse scroll direction independent of the trackpad;
- smooth scrolling for notched wheels;
- scroll speed, and turning off scroll acceleration;
- pointer speed and acceleration curve;
- button remapping (back/forward, system actions, keystrokes);
- per-device settings;
- modifier + scroll for horizontal scroll or zoom.

Out: button-hold-and-drag gestures (they compete with normal drag
behaviour; maybe never), per-application settings, trackpad settings
beyond leaving the trackpad alone. Why: these cover the actual pains
with a Logitech G703 and Razer mice; the rest adds complexity for
little gain.

## 2026-12-29: The config file is the source of truth

A plain text file, edited by hand, is the configuration. The CLI and
the GUI are conveniences that edit that file; they must preserve the
user's comments and layout. Why: Unix tradition (ssh_config,
rc.conf); the file can be read, diffed, versioned and fixed with any
editor.

## 2026-12-29: Native GUI in SwiftUI, later

The GUI is a separate SwiftUI app. It does not link the Rust code:
it edits the config file and calls the CLI for queries. Why: the
native toolkit is the simplest path on macOS, a web runtime is dead
weight for a settings panel, and one shared contract (file + CLI)
keeps all logic in one place.

## 2026-12-29: No paid Apple Developer Program

Nothing is paid for. No Developer ID signing, no notarization, so no
official Homebrew cask. Consequence: macOS may drop the Accessibility
/ Input Monitoring grant when the binary changes; the tool must
detect a missing grant and guide the user to restore it.

## 2026-12-29: Latest macOS only

Target macOS 27 only. Older versions get support if someone needs it
(YAGNI). Why: the main user runs the latest release, and older APIs
and quirks are pure cost.

## 2026-12-29: Open source, BSD-2-Clause

Public repository under the BSD-2-Clause licence, the licence of the
FreeBSD project.

## 2026-12-29: Commits only on request

The agent never commits on its own. Why: the user reviews every
change before it enters history.

## 2026-12-29: Name mvibes, two binaries

The project is called mvibes. It ships two programs: a daemon that
holds the event tap, and a control tool that edits the config and
talks to the daemon (exact names pending). Why: one program per job,
as in the BSD base system; only the daemon needs input permissions;
both live in one Cargo package and share code at no cost.

## 2026-12-29: Config at ~/.config/mvibes/mvibes.conf

One plain text file per user, ssh_config style: global settings,
then per-device blocks. Why: settings belong to the user, not the
system (the daemon is a per-user LaunchAgent); ~/.config is where
command-line tools on macOS keep hand-edited config; ~/Library is
for files programs manage themselves. More files or an include
directive only if a need appears.

## 2026-12-29: Program names mvibesctl, mvibesd, mvibes

The daemon is mvibesd. The control tool is mvibesctl; mvibes is
installed as a link to it, as a short name for daily use. Docs use
mvibesctl as the canonical name. Why: idiomatic BSD naming, with a
short name for the command typed most often.

## 2026-12-29: The user handles signing and permissions

Certificates, Keychain, code signing and privacy permissions are done
by the user, with the agent explaining each step. Why: these change
the security state of the machine; the user wants to understand and
control them.

## 2026-12-29: Smooth scrolling like Windows, no knobs

Smooth scrolling is a short, fast animation that only gives a sense
of direction, as on Windows: no long glide, no momentum. The first
part of each notch is sent at once, so smoothing never adds input
lag. No tuning setting in version 1; the constants are tuned by feel.
A setting is added only if the default proves wrong. Why: the user is
used to Windows scrolling, and over-smoothed scrolling feels laggy.

## 2026-12-29: No pointer acceleration curve

Pointer settings are acceleration on/off and a speed. No custom
curve (YAGNI).

## 2026-12-29: Daemon status over a Unix socket

mvibesctl asks mvibesd for its status over a Unix domain socket.
Why: a status file can go stale when the daemon dies and invites
editing; a socket that does not answer means the daemon is not
running, by construction.

## 2026-12-29: No modifier + scroll zoom

Dropped from version 1. Shift + scroll already scrolls horizontally on
macOS, and zoom works differently in every application, so it is
much work for little gain.

## 2026-12-29: CLI and config sketch accepted

The config format (keyword value lines, global settings then
`device "pattern"` blocks that override them, buttons numbered from
1, button 1 not remappable) and the command set (status, devices,
check, get, set, unset, edit; `-f file`; exit 0/1/2) are agreed as
a draft. The daemon reloads the file when it changes and keeps the
last valid config on error. Details become the manual pages.

## 2026-12-29: No pointer settings in version 1

Pointer speed and acceleration are dropped. macOS already has a
pointer acceleration switch (System Settings, Mouse, Advanced), and
the user's mice set their speed in hardware (DPI stored on the
mouse), which is better than any software scaling. The per-device
HID properties for this were also not present on macOS 27.2. Revisit
only for a mouse without adjustable DPI. Replaces the earlier entry
"No pointer acceleration curve".

## 2026-12-29: Spike results for scroll and device identity

Tested on macOS 27.2 with a Logitech G703 (Lightspeed receiver) and
the built-in trackpad:

- Listing devices (IOHIDEventSystemClient services) needs no
  permission. The G703 shows up as "USB Receiver", 046d:c539.
- The undocumented but public CGEvent field 87 holds the registry ID
  of the sending service, for scroll and button events alike. The
  private CGEventCopyIOHIDEvent/IOHIDEventGetSenderID route returned 0
  for button events, so it is not used.
- Wheel and trackpad scroll are told apart by the continuous flag
  (field 88) and the scroll/momentum phases.
- Editing scroll deltas in place has no effect on macOS 27.2. Instead
  the tap (HID level) swallows wheel events and posts new ones at the
  session level, marked through kCGEventSourceUserData. This also
  gives direction and fixed step size (no system scroll acceleration)
  for free.
- Smooth scrolling: each notch adds 100 px to a distance played out
  by a separate thread at 8 ms frames with exponential ease-out
  (tau 30 ms). The first step goes out at once. The user found it
  close to Windows 11, with no perceptible lag.
- A listen-only tap needs Input Monitoring, an active tap needs
  Accessibility. When run from a terminal or editor, the grant
  belongs to that application.

## 2026-12-29: Scroll step in pixels, default 100

`scroll-pixels N` (default 100) replaces `scroll-lines` from the CLI
sketch. Why: on macOS the size of a "line" is up to each application
(3 lines came out as 30 px in testing), while pixels mean the same
everywhere, smooth or not. 100 px per notch matches Windows 11's
default of 3 lines in a browser.

## 2026-12-29: Back and forward through a built-in app table

`back` and `forward` pick the method per application: for apps in a
small table inside mvibes (Safari, Finder, ...) they send the app's
keyboard shortcut; everywhere else, games included, buttons 4 and 5
pass through unchanged. The frontmost application decides, since a
shortcut goes to it. Why: the user should not need to know which app
wants which key; per-application config blocks would add a second
dimension to the config to solve this one problem. Simulated swipe
gestures are not used: private API, already broken once on macOS 27.

## 2026-12-29: No system actions or drag gestures in version 1

Mission Control, Spaces and other system actions, and middle-button
drag gestures, are left out. Drag gestures force a choice between
delaying every middle click and firing stray ones. If wanted later,
the cheap path is a modifier + button combination (e.g. cmd + middle)
sending the system's own shortcuts (ctrl+arrows), with no private API.
Button actions in version 1: back, forward, key, button, none.

## 2026-12-29: Spike results for buttons and shortcuts

- Buttons 2 to 5 reach the tap with field 87 set to the device. The
  G703 DPI button is handled by the mouse and never reaches macOS.
- NSWorkspace's frontmost application stays current in a process
  that only runs a CFRunLoop (no NSApplication).
- Shortcuts must be sent as the key that types the character in the
  current layout. US key codes fail on ABNT2 (cmd+[ became cmd+´),
  and attaching the Unicode character does not help. Looking the
  character up with TISCopyCurrentKeyboardLayoutInputSource and
  UCKeyTranslate (public Carbon API) works in Safari and Finder.
- macOS system shortcuts can be bound to mouse buttons (Desktop &
  Dock, Shortcuts). The user had Mission Control on button 4, which
  fired in every app and hid Chrome's own back. mvibesctl status
  should warn when a mapped button is also a system shortcut.

## 2026-12-29: Correction: in-place scroll edits were never tested

The first spike entry says editing scroll deltas in place has no
effect on macOS 27.2. That was a bug in the spike. Setting DeltaAxis1
also rewrites the fixed-point and pixel deltas; the test then negated
those again, which undid the reversal. In-place editing may well work.
Swallowing the event and posting our own stays the method anyway:
smooth scrolling needs it, and one path is simpler than two.

## 2026-12-29: No per-device settings in version 1

One configuration applies to every mouse. No `device` blocks, no `-d`
flag, no `devices` command. Why: with pointer speed gone, the user
wants the same scrolling and buttons on every mouse, and receivers
report useless names ("USB Receiver" for a G703). If a mouse ever
needs its own settings, event field 87 identifies the sender.

## 2026-12-29: No per-application settings in version 1

Considered again after the config became simpler, and still left out.
Why: the one known need, back and forward, is met by the built-in app
table. The format does not prevent adding it once a real case appears.

## 2026-12-29: Tests must earn their place

No coverage target; test only what can break unnoticed. The criteria
are in CLAUDE.md. Why: needless tests slow development and add code
without practical gain.

## 2026-12-29: No AI attribution in commits

Commit messages carry no co-author or generated-by lines.

## 2026-12-29: What each scroll setting means alone

- `scroll-pixels N`: every notch scrolls N pixels, with no system
  acceleration. Left out, macOS decides the distance.
- `scroll-smooth yes`: that distance is animated instead of jumping.
- `scroll-direction`: left out, the direction is not changed.

So an empty file changes nothing. The 100 px default is in the sample
config, not in the code. Why: a setting that is absent must never have
an effect the user cannot see in the file.

## 2026-12-29: Scrolling with a modifier held is left to macOS

Wheel events with cmd, shift, ctrl or option held pass through
untouched. Why: macOS and applications give them other meanings
(horizontal scroll, zoom), and replaced events might break those.

## 2026-12-29: The daemon polls its config file

mvibesd looks at the file's modification time once a second. Why: it
is a few lines and handles editors that replace the file, a file that
appears later and symlinks, each of which needs care with kqueue.

## 2026-12-29: Dependencies clap and objc2

clap 4 (argument parsing) and the objc2 family 0.6/0.3 (Apple
framework bindings), with only the features we use. Both are widely
used and maintained by known people. They bring 17 crates in total, 10
of them from clap.

## 2026-12-29: mvibesctl edit opens the file itself

Not a temporary copy as visudo does. Why: "code" and other editors with
a window return at once, so the copy was deleted before it was opened
and the user saw an empty file. A copy protects little here: mvibesd
keeps the last valid config when the file has errors. The price is
that a mistake can be saved, and that `edit` creates the file from the
sample even if the user then changes nothing.

## 2026-12-29: Installed by a script, started by launchd

install.sh puts the programs in ~/.local and a LaunchAgent in
~/Library/LaunchAgents; uninstall.sh removes all of it, the config only
with `-c`. Why: no root needed, and simpler than Homebrew while there
is one user and no public repository. launchd restarts mvibesd after a
crash but not after a clean exit, so `pkill mvibesd` stays the way out.

## 2026-12-29: install.sh signs with a certificate called mvibes

If the keychain has one, install.sh signs mvibesd with it, so that the
permission survives upgrades; otherwise it says what that costs. The
script never creates certificates. The user creates the certificate and
runs the script.

## 2026-12-29: install.sh -m installs without launchd

For starting mvibesd by hand from a terminal. It does not sign, because
the permission then belongs to the terminal, and it removes the
LaunchAgent of an earlier install, which would start mvibesd at login.
Rejected: a second install script, which would repeat most of the
first. uninstall.sh serves both.

## 2026-12-29: A line is 40 pixels when macOS decides the distance

Without `scroll-pixels`, but with smoothing or a direction set, the
distance is the lines macOS reports, fraction included, times 40. Why:
we replace the event with one in pixels, and used the event's own pixel
value, 10 per line. Applications take a pixel event literally but choose
their own size for a line, so the wheel became much slower than without
mvibesd. 40 is what we believe Chrome uses; it is to be tuned by feel.
Rejected: passing the event through, which cannot be animated, and a
`scroll-acceleration` setting, which could contradict `scroll-pixels`.

## 2026-12-29: Every change bumps the version

In the same commit, by semantic versioning: patch, minor or major as
the change deserves. Before 1.0.0, a breaking change bumps the minor
part. The rule is in CLAUDE.md.

## 2026-12-29: The programs tell their version

`--version` (or `-V`) in both, and the version of the running daemon in
`mvibesctl status`. Why: the version changes with every change, and
after an upgrade the old daemon may still be running.

## 2026-12-29: The help summarises the settings

`mvibesctl --help` and `set --help` end with the settings and their
values, and the error for an unknown setting points there. Why: the
manual has it all, but nothing led to it, and names are easy to forget.
Rejected: a command of its own, one more thing to remember.

## 2026-12-30: Completion for zsh, in a file of its own

zsh/_mvibesctl completes commands, settings and values; after `get` and
`unset`, only the settings in the file. install.sh installs it, and the
user adds its directory to fpath. Rejected: clap_complete, a dependency
that would complete the commands but not the settings, which are free
text to clap. The price is one more place to change with a new setting.
Other shells when someone needs them.

## 2026-12-30: Bad usage is reported as "progname: message"

And then a `usage:` line, as CLAUDE.md asks, instead of clap's own
layout; its tips are dropped. We take the text of clap apart, because
building every message from the parts of its error would be much longer.
A test notices if an update changes the layout. mvibesctl without a
command still prints the whole help, which lists the commands.

## 2026-12-30: mvibesctl enable and disable

`enable` writes the LaunchAgent and has launchd start mvibesd; `disable`
undoes both. install.sh uses them. Why: the launchctl commands are hard
to remember, and going from `install.sh -m` to launchd meant installing
again. They are in mvibesctl, because mvibesd holds the permission and
should do as little as possible. `enable` always loads the service
afresh, restarting a running mvibesd: one path, right in every case.

Rejected: uninstalling from the program, since only the installer knows
what it installed, and Homebrew would not expect it; and `restart`, as
changes to the config and the permission are noticed without it. Look at
`restart` again with a Homebrew formula, whose upgrades leave the old
mvibesd running. That formula should have no `service` block, or there
would be two ways to register the same program.

## 2026-12-30: status tells how to grant the permission

When it is missing, `mvibesctl status` explains on stderr what to do,
the old entry that has to be removed after an upgrade included. Rejected:
a command that asks for the permission, since `enable` restarts mvibesd,
which then asks; and asking from `status`, which should only look, and
would ask in the name of mvibesctl instead of mvibesd.
