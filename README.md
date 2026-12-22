# Blood Transfusion

[![CI](https://github.com/robzilla1738/blood-transfusion/actions/workflows/ci.yml/badge.svg)](https://github.com/robzilla1738/blood-transfusion/actions/workflows/ci.yml)

Send files from one computer to another with a short code. The transfer, its encryption and the
command line are written in [Blood](https://blood-lang.org). There is also a small desktop window,
written in Rust on [Rune](https://github.com/anomalyco/rune), that runs the same program.

```
$ transfuse send holiday/
Sending holiday (214 files, 1.8 GB). On the other computer, run:

    transfuse receive 7-crossover-clockwork

Waiting for them. Keep this open.
```

```
$ transfuse receive 7-crossover-clockwork
Receive holiday (214 files, 1.8 GB)? [Y/n]
```

There are no accounts and nothing is stored online. The code sets up an encryption key that only
the two computers have. Data goes directly between them when it can, and through a relay that
sees only encrypted bytes when it can't.

The other person doesn't need this program. It speaks the
[magic-wormhole](https://magic-wormhole.readthedocs.io) protocol, so `wormhole receive CODE` and
`wormhole send` work with it.

## Before you rely on it

- **Don't use it for sensitive data.** The cryptography follows published designs and matches the
  reference implementation on test vectors, but nobody has audited it. SPAKE2 and the encryption
  layer were written for this project. Blood itself is pre-alpha.
- It is tested on Linux x86-64. Blood also targets Apple Silicon Macs, but this hasn't been tried there.
- The window depends on Rune, which is young too. The version is pinned to one commit.

## Build

Install Blood 0.0.19 (it needs Clang 16 or later), then:

```
blood pkg fetch
blood build transfusion.main -o transfuse
```

The result is one 2.5 MB file that needs only the system C library. Put it anywhere on your `PATH`.

For the window, install [Rust](https://rustup.rs), then:

```
cd app
cargo build --release
```

The first build downloads about 700 MB of Rune and takes several minutes. Put
`app/target/release/blood-transfusion` in the same folder as `transfuse`, or have `transfuse` on
your `PATH`. On Linux it needs `libxkbcommon` and `libwayland-client`, which desktops have.

## Use

```
transfuse send FILE                    one file
transfuse send FOLDER FILE ...         folders, or several things at once
transfuse send --text "some words"     text; --text - reads standard input
transfuse receive CODE                 asks before accepting; -y doesn't
transfuse receive CODE -o PATH         save in a folder, or under another name
```

**If a transfer breaks**, send the same thing again and receive in the same folder. It continues
from where it stopped, after checking that the part already there matches. Both sides need
`transfuse` for this.

**Existing files are never overwritten.** A second `photo.jpg` becomes `photo-2.jpg`.

**Codes work once.** A wrong guess uses the code up, so a two-word code gives an attacker one chance
in 65,536. Use `--words 4` for more. `--verify` shows a fingerprint on both sides to compare.

**`--relay-only`** keeps your IP address from the other side. The relay still sees it.

`transfuse send --help` and `transfuse receive --help` list everything.

| Exit code | Meaning |
|---|---|
| 0 | Done, and checksums match |
| 2 | Wrong usage |
| 3 | Network trouble |
| 4 | Codes don't match |
| 5 | Declined |
| 6 | The other side stopped, or sent something unacceptable |
| 7 | A file couldn't be read or written |

## The window

<p>
  <img src="app/code.png" width="49%" alt="The sending window, showing a code">
  <img src="app/window.png" width="49%" alt="The receiving window at 35 percent">
</p>

Drop files on it, or type a line of text, and it shows the code. Under Receive, type a code and
choose whether to save what is offered. It has no encryption or networking of its own: it starts
`transfuse` and shows what it reports, so either end can use the window or the command.

It doesn't offer `--verify`, `--relay-only` or longer codes. Use the command for those.

## Using it from another program

With `--json`, `transfuse` writes one JSON object per line to standard output and reads answers,
`yes` or `no`, from standard input. This is what the window uses.

| Event | Fields |
|---|---|
| `code` | `code`, `what` |
| `offer` | `name`, `folder`, `files`, `bytes` |
| `ask` | `question`; answer it |
| `connected` | `relay`: true or false |
| `progress` | `done`, `total`, `speed` in bytes per second |
| `waiting` | every few seconds; if it can't be written, `transfuse` stops |
| `checking`, `done` | |
| `saved` | `path` |
| `text` | `text`, received |
| `note` | `text`, for people |
| `failed` | `code` as in the table above, `text` |

## Servers

Two public servers, run by the magic-wormhole project, are used by default: a mailbox where the two
sides meet, and a relay for when they can't connect directly. To use your own, set
`TRANSFUSE_MAILBOX` (such as `wss://example.org/v1`) and `TRANSFUSE_RELAY` (`example.org:4001`), or
use `--mailbox` and `--relay`. Both sides need the same mailbox.

## Limits

- Two computers that are both behind home routers usually go through the relay. There is no hole
  punching. The public relay is slow: 20 MB between two data centres took about 30 seconds, with this
  program and with `wormhole` alike. For large files, use the same network or your own relay.
- `HTTPS_PROXY` is used to reach the mailbox only. Behind a proxy that blocks other connections, text
  works and files don't.
- Folders are sent uncompressed. While one is unpacked, the receiver needs twice its size on disk.
- Links to files are sent as the files. Links to folders, sockets and names that aren't UTF-8 are
  skipped, and listed.
- No Tor support.

## Tests

```
blood test                                   the cryptography, codes and archives
blood build e2e.main -o transfuse-e2e
./transfuse-e2e run ./transfuse              real transfers through private servers
cd app && cargo test -- --include-ignored    the window, and transfers from window to window
```

The end-to-end tests bring their own mailbox server, relay and hostile sender, also in Blood. They
cover broken and resumed transfers, wrong codes, a server restart, files past 4 GB (10 GB of free
disk) and malicious archives. With `--wormhole PATH` they also run every direction against the
reference client. [CI](.github/workflows/ci.yml) runs all of this on Linux and a Mac, then sends files between
the two through the public servers.

## Licence

MIT. The fonts in `app/fonts` are under the SIL Open Font License; their licences are beside them.
