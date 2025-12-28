
# venus-wrapper

This crate implements a WebAssembly wrapper library of nushell, for the venus-web project.

> Note: This was last tested with wasm-pack 0.13.1 and cargo 1.90.0

## building the project

Inside the `venus-wrapper` directory, you can build the library with `wasm-pack build`.
For venus-web, we use the `--target web` flag to generate direct JS and TS files.

## testing the project

The host-system tests for the project can be run with `cargo test`.
The wasm tests for the project can be run with `wasm-pack test --node` (requires nodejs).


