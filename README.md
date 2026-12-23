# Chess WASM

This is a simple WASM Rust client for the Chess API which plays a game of chess and pushes each update to a MQTT topic.
The idea is then using different clients which retrieve the information from this topic and create different visualizations.

# Build & Run
This is a WASM application so you need to build it properly. 
Use this line for building the application:
```
cargo build --target wasm32-wasip2 [--release]
```
And this one for running the application:
```
wasmtime run -S http -S inherit-network -S allow-ip-name-lookup --dir=. target/wasm32-wasip2/debug/chess_wasm.wasm 
```
A config.toml file has been included in the project so it can also be run using the line below. Optional ELO levels can be provided from 1320 to 3190 (Stockfish own limits).
```
cargo run --target wasm32-wasip2 [-- [--elo_white <ELO>][--elo_black <ELO>]]
```


