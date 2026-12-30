# mvibes

Mouse settings for macOS that macOS does not have: scroll direction
apart from the trackpad, smooth scrolling, a fixed distance per wheel
notch, and buttons that go back and forward in Safari and Finder too.

`mvibesd` applies a plain text file to every mouse; `mvibesctl` helps
to edit that file. The trackpad is never touched.

Requires macOS 27 and a Rust toolchain. To install for the current
user, without root, and start `mvibesd` now and at every login:

    ./install.sh

macOS asks for the Accessibility permission. It is tied to the
signature of the program, so it is lost with each new build unless the
keychain holds a code signing certificate called `mvibes`, which
`install.sh` then uses. A self-signed one will do.

To start `mvibesd` by hand instead, install with `./install.sh -m`. The
permission is then that of the terminal, and needs no certificate.

    mvibes edit         change the settings
    mvibes status       is it running, does it have the permission
    pkill mvibesd       back to the normal mouse, until the next login
    mvibes enable       start mvibesd, now and at every login
    mvibes disable      stop it, and no longer start it at login

`./uninstall.sh` removes everything except the settings; with `-c`,
those too.

To try it without installing, run `cargo build --release` and then
`target/release/mvibesd`; stop it with ctrl+C.

The manual is in `man/`: mvibesctl(1), mvibes.conf(5) and mvibesd(8).
