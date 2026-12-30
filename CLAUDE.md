# mvibes

Mouse configuration for macOS: scroll, acceleration, button mapping.
Written in Rust, in the spirit of the FreeBSD base system utilities:
small, plain, readable code that does one job well.

Start every session with `docs/status.md`: what works, what is next and
what is untested. Read `docs/decisions.md` before proposing anything;
it holds what has already been agreed and why. Later entries replace
earlier ones.

## Push back

The user brings a pain and usually a proposed solution. The pain is
the requirement; the solution is a hypothesis. When a proposal looks
wrong, overcomplicated, unidiomatic, or solves the pain worse than an
alternative, say so before doing it: explain why, offer the
alternative, and ask. Disagreement is wanted. Obedience to a bad idea
is a failure, not a service. Once the user has heard the argument and
decided, follow the decision.

## How we work

1. Talk first. Any change that is not trivial starts as a short
   proposal in chat: what, why, and what was rejected. Wait for an OK.
2. Record decisions. When something is agreed (scope, CLI, config
   format, a dependency), add an entry to `docs/decisions.md`.
   Decisions live in the repo, not in chat history.
3. Small steps. One change does one thing and builds on its own.
4. Verify before saying done. Run:

       cargo fmt --check
       cargo clippy --all-targets -- -D warnings
       cargo test

   Code that touches devices or events cannot be fully tested here;
   write the manual test steps and say plainly what was not verified.
5. Commit only when asked. Never add a co-author or any other line
   crediting an AI.
6. Bump the version in `Cargo.toml` with every change, in the same
   commit, `Cargo.lock` included. Choose the part by what the change
   means to the user: patch for a fix or anything that does not alter
   how mvibes is used, minor for a new feature, major for a change that
   breaks an existing config, command or output. Before 1.0.0, a
   breaking change bumps the minor part.
7. Leave the project ready for another session. Before finishing,
   update `docs/status.md`; it must make sense to someone who has not
   seen the chat.

Subagents are welcome for independent work, to save time or to keep
the main context clean. They see none of the chat, so give them the
goal, the files to read, the interfaces to respect and the limits
above. Parallel work that touches the same crate goes in separate git
worktrees. Review what comes back before calling it done.

Ask before:

- adding a dependency;
- changing anything user-facing: command names, flags, output format,
  config format, exit codes;
- touching the live system: `defaults write`, `launchctl`, installing
  a LaunchAgent, running a binary that grabs input events.

Never do, only explain: creating or using certificates, anything in
the Keychain, code signing, granting or resetting privacy permissions
(`tccutil`). The user runs these steps. Explain each step, what it
changes on the system and how to undo it.

## Code

The model is FreeBSD style(9) translated to Rust. Code is read far more
than it is written; optimise for the next reader.

- Top-down and obvious. A reader should follow a function without
  jumping around. Prefer a plain `for` loop to a clever iterator chain.
- Plain functions, structs and enums. No trait without two real
  implementations. No generics for imagined reuse. No macros of our
  own. No builder patterns.
- Flat module tree, small files. Each file starts with a short comment
  saying what it is for.
- Comments say why, not what. If the what needs a comment, rewrite
  the code.
- Errors are values with a message a user can act on. No panics on
  bad input or missing devices. `unwrap` only on true invariants, and
  then as `expect("why this cannot fail")`.
- All `unsafe` and FFI live in one place (the macOS system layer).
  Every `unsafe` block has a `// SAFETY:` comment. Everything else is
  safe Rust.
- Dependencies are welcome when they make our code simpler. They must
  be trustworthy: widely used, actively maintained, known maintainers,
  few transitive dependencies. When proposing one, state those facts
  (check `cargo tree`). Record it in `docs/decisions.md`.
  `Cargo.lock` is committed.
- `rustfmt` defaults. Do not fight the formatter.
- No dead code, no speculative options, no "for later" abstractions.

## Tests

A test must be able to catch a mistake that someone could plausibly
make and not notice. Before writing one, name that mistake.

Worth testing:

- parsing and rewriting the user's config file: bad input, comments
  and layout preserved;
- arithmetic with state or rounding, such as the scroll animation;
- a bug that already happened, when it could come back.

Not worth testing:

- code that is obviously right on reading, getters, constants;
- the standard library, a dependency or the compiler;
- FFI calls behind mocks: they prove only that the mock works. Write
  manual test steps instead.

No coverage target. Prefer a few tests of whole behaviour through a
public function to many tests of its pieces. Delete a test that only
repeats the code.

## Programs that touch input

A bug here can leave the user without a working mouse.

- Tap only the event types a feature needs. Never tap pointer motion,
  the primary button or the keyboard.
- Trackpad events are recognised first and passed through untouched.
- Event-tap code fails open: on any error, pass the event through
  unchanged.
- The tap callback does no I/O and never blocks.
- There is always a way out: a documented command or signal that
  stops the tool and restores defaults.
- Never leave a test process holding an event tap; run it with a
  timeout.

## Command-line behaviour

Follows traditional Unix conventions (details in the manual page once
the CLI is agreed):

- Silent on success. Print only what was asked for.
- Errors go to stderr as `progname: message`.
- Bad usage prints a `usage:` synopsis to stderr and exits non-zero.
- Output is plain text that is easy to read and easy to `grep`.

## Documentation

- The manual page (mdoc, in `man/`) is the user documentation. It
  changes in the same commit as the behaviour it describes.
- `README.md` stays short: what it is, how to build, pointer to the
  manual.
- `docs/decisions.md` holds the why.
- `docs/status.md` holds where the work stands. Rewrite it; it is not
  a log.
- Do not add new documentation files without asking.

## Writing

Applies to comments, docs, commit messages and replies.

- Plain, direct, short. No marketing, no filler, no emojis.
- Say what is true, including what failed or was not checked.
- Commit messages: `area: imperative summary` (72 chars max), blank
  line, then a body explaining why.
- Repository text (code, comments, docs, commits) is in English.
  Conversation with the user is in Portuguese.
