# mvibes

Mouse settings for macOS that macOS does not have: scroll direction
apart from the trackpad, smooth scrolling, a fixed distance per wheel
notch, and buttons that go back and forward in every application.

`mvibesd` applies a plain text file to every mouse; `mvibesctl` helps
to edit that file. The trackpad is never touched.

    cargo build --release
    target/release/mvibesctl edit
    target/release/mvibesd

Stop `mvibesd` with ctrl+C and the mouse is back to normal. It needs
the Accessibility permission. Requires macOS 27.

The manual is in `man/`: `man man/mvibesctl.1`, `man man/mvibesd.8` and
`man man/mvibes.conf.5`.
