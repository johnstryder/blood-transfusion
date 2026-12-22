# Contributing

Bug reports and small, focused pull requests are welcome. For anything larger, open an issue first.

Install Blood 0.0.19 and, for the window, Rust, as in [Build](README.md#build). `blood guide` explains
the language. Before you open a pull request, run what CI runs:

```
blood pkg fetch && blood check && blood test
blood build transfusion.main -o transfuse
blood build e2e.main -o transfuse-e2e
./transfuse-e2e run ./transfuse
cd app && cargo test --locked -- --include-ignored
```

Run the two `blood build` commands one after the other. The end-to-end tests need 10 GB of free disk;
`--only WORD` runs those with that word in their name. A change to the cryptography or the protocol
should come with a test against the reference client (`--wormhole PATH`).
