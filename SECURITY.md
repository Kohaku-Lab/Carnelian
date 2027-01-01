# Security

Please report a vulnerability in private: open the **Security** tab of this repository and choose **Report a vulnerability**.
Do not open an issue for it.

Say what an attacker can do, and add a program or the steps that show it. Name your system and the version or commit.

There is no release yet, so only the latest commit on `main` gets fixes.

`carnelian run`, `carnelian check` and an import from Python can run `cargo`, and Cargo runs the build scripts of crates. Treat a `.crn`
project that you do not trust like any other program.
