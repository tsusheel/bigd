# BIGD

Before I Go Deaf.

A terminal music player with as little clutter as possible. Put something on and listen in peace.

## Run

```bash
cargo run --release -- /path/to/music
```

After the first scan, the library is saved locally in SQLite so `cargo run --release` opens it right away.

On Linux, building requires `pkg-config` and `libasound2-dev`.

Press `?` inside the app for keybindings & commands.
