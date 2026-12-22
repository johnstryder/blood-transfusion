# Where this stands (22 December 2026)

`main` holds the finished program, tests, README and CI. This `film` branch is `main` plus the unfinished
video tools in `film/`. Delete the branch when the video is done. `net` was an experiment; delete it now.

## Proven

- Linux: `blood test`, all 50 end-to-end transfers, and the window's tests pass, here and on GitHub.
- Two GitHub Linux machines on different networks sent files to each other through the public servers,
  including to and from the standard `wormhole` client.

## Not proven

- **Anything on a Mac.** GitHub had no free Mac runner. The Mac branches in `e2e/src/cases.blood` (`script`,
  and names that aren't UTF-8), `app/bundle.sh` and `release.yml` have never run.
- A direct connection between two real computers on one home network, and a transfer between two homes.
- `film/mac.sh` has never run. `film/cut.py` works, tried on a Linux recording only. `film/linux.sh` works up to typing the code and pressing
  Receive; its last test stopped there because of a stale test server, not the script.

## 1. Test on your Mac (Apple Silicon)

Needs the Xcode command line tools (Clang 16 or later) and Rust.

    git clone https://github.com/robzilla1738/blood-transfusion && cd blood-transfusion
    RUNNER_TEMP=$(mktemp -d) GITHUB_PATH=/dev/null sh .github/install-blood.sh
    export PATH="$HOME/.blood/bin:$PATH"
    blood pkg fetch && blood check && blood test
    blood build transfusion.main -o transfuse
    blood build e2e.main -o transfuse-e2e
    pipx install magic-wormhole==0.21.1
    ./transfuse-e2e run ./transfuse --wormhole "$(command -v wormhole)"     # needs 10 GB of free disk
    cd app && cargo test -- --include-ignored && cargo build --release && cd ..
    mkdir -p dist && sh app/bundle.sh dist && open "dist/Blood Transfusion.app"

Run the `blood build` commands one after the other: two at once fail.
Then send something to a computer on another network, and to one on the same network.

## 2. Publish the downloads

Once the Mac tests pass, change "tested on Linux x86-64 ... hasn't been tried" in the README. Then
`git tag v0.1.0 && git push origin v0.1.0` makes `release.yml` build both downloads and publish them.
It needs a Mac runner too. The app is only signed ad hoc, so people who download it have to allow it in
System Settings > Privacy & Security. Signing it properly needs an Apple Developer account.
Add a download section to the README afterwards.

## 3. The video

Quickest: record your own screen (Cmd-Shift-5) while the window sends a file to another computer.

With the tools: `film/mac.sh APP FILE CHANNEL` (needs `cliclick`, and permission to control and record the
screen) films a Mac dragging in a file. `film/linux.sh` films a Linux machine receiving it; set `APP` to the
window's program and `GET_CODE` to a command that prints the code, such as
`transfuse receive -y CHANNEL`. `CHANNEL` is any code, used once, that both sides know. Then
`python3 film/cut.py plan.json out.mp4` (needs ffmpeg, Pillow) puts them side by side; see
`film/plan.example.json`. `start` is when each recording began, `from` and `to` are times on that same
clock. Adjust `crop` to the Mac window: on a Retina screen, double the numbers.

The public relay runs at about 0.7 MB/s, so a file of about 6 MB takes 8 seconds.
