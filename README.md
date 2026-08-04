# poprako-agent

Agent abstraction traits and types for the PopRaKo ecosystem.

## Status

The public API is under construction. This crate currently ships an empty
library scaffold: publish metadata, toolchain pinning, formatting rules,
and CI are in place, but no agent types or traits have been defined yet.

Planned surface:

- Core agent trait: declares input, output, and error types for an agent.
- Execution context: shared state passed into an agent during processing.
- Error model: discriminated errors for agent failures.
- Shared types: messages and payloads used across agent implementations.

Consuming crates (such as `poprako-bot`) will depend on this crate for a
uniform way to define, compose, and drive agents.

## Requirements

- Rust edition **2024**
- Minimum supported Rust version: **1.95**

## Usage

Add the dependency:

```toml
[dependencies]
poprako-agent = "0.1"
```

## Development

```sh
cargo check
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## License

Licensed under the [MIT License](LICENSE).
