//! Real-world compression ratio measurements for sakana-smart-trim.

use smart_trim::clean::{trim_output, TrimParams};

#[test]
fn measure_smart_trim_savings() {
    let params = TrimParams::default();

    // 1. Verbose cargo test (60 crates compiling + 120 passing tests + ANSI colors)
    let mut cargo_pass = String::from("exit code 0\nelapsed 8.4s\n");
    for i in 0..60 {
        cargo_pass.push_str(&format!("\x1b[1;32m   Compiling\x1b[0m dep_crate_{i} v1.2.{i}\n"));
    }
    cargo_pass.push_str("\x1b[1;32m    Finished\x1b[0m `test` profile in 8.1s\n");
    cargo_pass.push_str("running 120 tests\n");
    for i in 0..120 {
        cargo_pass.push_str(&format!("test suite::module_{}::test_case_{i} ... \x1b[32mok\x1b[0m\n", i % 10));
    }
    cargo_pass.push_str("\ntest result: \x1b[32mok\x1b[0m. 120 passed; 0 failed; 0 ignored; 0 measured\n");

    let trimmed_pass = trim_output("bash", Some("cargo test"), &cargo_pass, &params).unwrap();
    let pass_saved = 100.0 * (1.0 - (trimmed_pass.len() as f64 / cargo_pass.len() as f64));
    eprintln!(
        "[BENCH] cargo test (pass): {} bytes -> {} bytes ({:.1}% saved)",
        cargo_pass.len(),
        trimmed_pass.len(),
        pass_saved
    );
    assert!(pass_saved > 90.0);

    // 2. Verbose cargo test with 2 failures among 120 tests
    let mut cargo_fail = String::from("exit code 101\nelapsed 6.2s\n");
    for i in 0..30 {
        cargo_fail.push_str(&format!("   Compiling dep_crate_{i} v0.1.0\n"));
    }
    cargo_fail.push_str("running 120 tests\n");
    for i in 0..118 {
        cargo_fail.push_str(&format!("test suite::case_{i} ... ok\n"));
    }
    cargo_fail.push_str("test suite::auth_check ... FAILED\n");
    cargo_fail.push_str("test suite::token_refresh ... FAILED\n\n");
    cargo_fail.push_str("failures:\n\n---- suite::auth_check stdout ----\nassertion failed: expected 200, got 401\n");
    cargo_fail.push_str("test result: FAILED. 118 passed; 2 failed; 0 ignored\n");

    let trimmed_fail = trim_output("bash", Some("cargo test"), &cargo_fail, &params).unwrap();
    let fail_saved = 100.0 * (1.0 - (trimmed_fail.len() as f64 / cargo_fail.len() as f64));
    eprintln!(
        "[BENCH] cargo test (fail): {} bytes -> {} bytes ({:.1}% saved)",
        cargo_fail.len(),
        trimmed_fail.len(),
        fail_saved
    );
    assert!(trimmed_fail.contains("assertion failed: expected 200, got 401"));
    assert!(fail_saved > 75.0);

    // 3. Progress bar + npm install noise
    let mut npm_log = String::from("exit code 0\nelapsed 12.1s\n");
    for i in 0..200 {
        npm_log.push_str(&format!("\x1b[2K\rDownloading packages... {i}/200 [{:>3}%]", i / 2));
    }
    npm_log.push_str("\rDownloaded 200/200 packages\n");
    for i in 0..80 {
        npm_log.push_str(&format!("added package-{i}@1.0.0\n"));
    }
    npm_log.push_str("added 80 packages in 12s\nfound 0 vulnerabilities\n");

    let trimmed_npm = trim_output("bash", Some("npm install"), &npm_log, &params).unwrap();
    let npm_saved = 100.0 * (1.0 - (trimmed_npm.len() as f64 / npm_log.len() as f64));
    eprintln!(
        "[BENCH] npm install (ANSI + \\r progress): {} bytes -> {} bytes ({:.1}% saved)",
        npm_log.len(),
        trimmed_npm.len(),
        npm_saved
    );
    assert!(trimmed_npm.contains("found 0 vulnerabilities"));
    assert!(npm_saved > 90.0);
}
