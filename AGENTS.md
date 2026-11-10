# Development

This repository is libnanocode (nanocodexyz/libnanocode): the nanocode Rust SDK compiled into one C library, `libnanocode`, with a header of five functions, for programs that are not written in Rust, Swift or TypeScript, and built to run inside a game engine's process. It follows nanocodexyz/nanocode-swift, whose bridge it started from: JSON commands go in through `nanocode_send`, and replies, events and calls for the host's tools come back as JSON messages. Here the host decides where those messages arrive (on the runtime's threads, or on the thread that calls `nanocode_poll`), how many threads the runtime starts, how much memory SQLite may hold, and which allocator every Rust, QuickJS and SQLite allocation goes through. Its sibling `../nanocodex` supplies the SDK, and `sdk-revision.json` records the SDK master revision this library builds against. Generic agent, durability, turn, event and tool logic belongs in the SDK, host-agnostic bridge glue in `src/*.rs`, and an application's tools, prompts and UI in the application.

## Rules

These principles come from nanocodexyz/nanocode's `AGENTS.md` and apply to every change here.

- Keep code simple and changes small. Match the surrounding code and preserve unrelated work.
- No code comments, doc comments, tests, test targets, test-only dependencies or Cargo features.
- `README.md` is the repository's homepage: what the library is, the five functions, how a game embeds it and how to build it.
- No magic constants or arbitrary caps: a limit comes from a platform or protocol, a measurement or caller policy. Surface invalid states; never hide them with silent truncation, clamping or fallbacks.
- Make invalid states unrepresentable: model a lifecycle as one enum whose variants carry only what that phase has.
- Lock-free on the Rust side: no Mutex, RwLock or Condvar; use nanocode-sync (`Atom`, `Slot`) as the SDK does, and a lock-free queue for polled messages.
- Preserve the C interface: `include/nanocode.h` and the JSON messages are what hosts compile and ship against.
- The library never calls into the host except through the callback it was started with and the allocator it was given. In poll mode the callback runs only inside `nanocode_poll`.
- Validate by building the library and running `examples/game` and `examples/turn` against `examples/mock.mjs`, and back performance and size changes with reproducible before/after measurements.
- Check behavior with harnesses in ignored `output/`. Keep every artifact there; never commit them, credentials or personal data.
- Work on master in the main checkout, commit only your own changes and push each one; no pull requests. There is no CI: build and release by hand. Use subagents only when asked.
- This file holds principles only and rarely changes. DECISIONS.md is the growing log: add what each change establishes and why, with the commands, dates and measurements behind it.

## Build

Install Rust 1.97 or newer and check the SDK out beside this repository at the revision in `sdk-revision.json` (`scripts/sdk.sh`). `scripts/build.sh` builds the static and the dynamic library for the host, or for `TARGET`, into `build/<target>/` with the header and `link.txt`, the system libraries a program links beside the static library. Keep `Cargo.lock` on the SDK's versions of shared crates.
