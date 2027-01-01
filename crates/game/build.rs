//! Notes which commit this is, so that a log says what it measured.

use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=../../.git/logs/HEAD");
    let found = Command::new("git").args(["rev-parse", "--short=7", "HEAD"]).output().ok().filter(|o| o.status.success());
    let commit = found.and_then(|o| String::from_utf8(o.stdout).ok()).unwrap_or_default();
    println!("cargo:rustc-env=CUBIT_COMMIT={}", commit.trim());
}
