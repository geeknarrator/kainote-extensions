# kainote-extensions

Standalone extensions for [Kainote](https://github.com/geeknarrator/kainote) using Extension Protocol v1 (JSON over `stdin`/`stdout`). Each extension is an independent program with zero dependency on Kainote crates.

## Extensions

- **`tictactoe`** — Unbeatable minimax Tic-Tac-Toe for the `1404 × 1872` e-ink page. Draw any mark in an empty cell to play `X`; scribble inside the **NEW** box (or tap **New** in the top bar) to start a fresh game.

## Build & Test

```sh
cargo test
cargo build --release
```

## Install `tictactoe`

Copy `extension.toml` and the release binary into `~/.kainote/extensions/tictactoe/`:

```sh
mkdir -p ~/.kainote/extensions/tictactoe
cp tictactoe/extension.toml target/release/kainote-tictactoe ~/.kainote/extensions/tictactoe/
```

Once installed, **Tic-Tac-Toe** appears automatically under the **APPS** tab on the tablet.

## Manual CLI Smoke Test

```sh
echo '{"v":1,"event":"open","state":null,"page":{"width":1404,"height":1872},"ink":[]}' \
  | ./target/release/kainote-tictactoe
```
