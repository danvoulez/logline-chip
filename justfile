set shell := ["bash", "-lc"]

# Canonical pipeline shortcuts

gen:
    cargo xtask gen

verify:
    cargo xtask verify

test:
    cargo xtask test

ship:
    cargo xtask ship

run-ping:
    cargo run -p logline-cli -- demo ping --input '{"message":"hello"}'
