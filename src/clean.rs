//! ANSI/carriage-return cleaning and structured compression for verbose tool outputs.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandKind {
    Test,
    Build,
    Install,
    Generic,
}

#[derive(Debug, Clone)]
pub struct TrimParams {
    pub max_bytes: usize,
    pub compact_threshold: usize,
}

impl Default for TrimParams {
    fn default() -> Self {
        Self {
            max_bytes: 200_000,
            compact_threshold: 1_800,
        }
    }
}

pub fn detect_command_kind(command: &str) -> CommandKind {
    let lower = command.to_ascii_lowercase();
    let test_patterns = [
        "cargo test",
        "cargo nextest",
        "pytest",
        "unittest",
        "jest",
        "vitest",
        "npm test",
        "npm run test",
        "pnpm test",
        "yarn test",
        "go test",
        "make test",
    ];
    if test_patterns.iter().any(|p| lower.contains(p)) {
        return CommandKind::Test;
    }

    let build_patterns = [
        "cargo build",
        "cargo check",
        "cargo clippy",
        "cargo component",
        "npm run build",
        "pnpm build",
        "yarn build",
        "tsc",
        "eslint",
        "ruff",
        "mypy",
        "gradle",
        "mvn ",
    ];
    if build_patterns.iter().any(|p| lower.contains(p)) {
        return CommandKind::Build;
    }

    let install_patterns = [
        "npm install",
        "npm ci",
        "pnpm install",
        "pnpm add",
        "yarn install",
        "pip install",
        "uv pip",
        "uv sync",
        "cargo fetch",
        "brew install",
    ];
    if install_patterns.iter().any(|p| lower.contains(p)) {
        return CommandKind::Install;
    }

    CommandKind::Generic
}

/// Remove ANSI escape codes (CSI, OSC, 2-byte escapes) and resolve `\r` overwrites.
pub fn strip_ansi_and_cr(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut no_ansi = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 0x1b && i + 1 < bytes.len() {
            match bytes[i + 1] {
                b'[' => {
                    // CSI: ESC [ ... final byte 0x40..=0x7E
                    i += 2;
                    while i < bytes.len() && !(0x40..=0x7E).contains(&bytes[i]) {
                        i += 1;
                    }
                    if i < bytes.len() {
                        i += 1;
                    }
                    continue;
                }
                b']' => {
                    // OSC: ESC ] ... BEL or ST (ESC \)
                    i += 2;
                    while i < bytes.len() {
                        if bytes[i] == 0x07 {
                            i += 1;
                            break;
                        }
                        if bytes[i] == 0x1b && i + 1 < bytes.len() && bytes[i + 1] == b'\\' {
                            i += 2;
                            break;
                        }
                        i += 1;
                    }
                    continue;
                }
                _ => {
                    i += 2;
                    continue;
                }
            }
        }
        no_ansi.push(bytes[i]);
        i += 1;
    }

    let cleaned = String::from_utf8_lossy(&no_ansi);
    if !cleaned.contains('\r') {
        return cleaned.into_owned();
    }

    // Resolve carriage returns per line: `\r\n` is normal newline, mid-line `\r` overwrites.
    let mut out = String::with_capacity(cleaned.len());
    for (idx, raw_line) in cleaned.split('\n').enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if let Some(pos) = line.rfind('\r') {
            out.push_str(&line[pos + 1..]);
        } else {
            out.push_str(line);
        }
    }
    out
}

/// Preserve Sakana Code's `exit code N\nelapsed X.Xs\n` header verbatim.
fn split_shell_header(text: &str) -> (&str, &str, Option<i32>) {
    if !text.starts_with("exit code ") {
        return ("", text, None);
    }
    let Some(nl1) = text.find('\n') else {
        return ("", text, None);
    };
    let code = text["exit code ".len()..nl1].trim().parse::<i32>().ok();
    let rest = &text[nl1 + 1..];
    if rest.starts_with("elapsed ") {
        if let Some(nl2) = rest.find('\n') {
            let split_at = nl1 + 1 + nl2 + 1;
            return (&text[..split_at], &text[split_at..], code);
        }
    }
    let split_at = nl1 + 1;
    (&text[..split_at], &text[split_at..], code)
}

fn is_build_progress_line(trimmed: &str) -> bool {
    const PREFIXES: &[&str] = &[
        "Compiling ",
        "Downloading ",
        "Downloaded ",
        "Checking ",
        "Updating ",
        "Locking ",
        "Fresh ",
        "Blocking waiting for file lock",
        "Packaging ",
        "Archiving ",
        "Generating ",
    ];
    PREFIXES.iter().any(|p| trimmed.starts_with(p))
}

fn is_passing_test_line(trimmed: &str) -> bool {
    // Rust cargo test
    if trimmed.starts_with("test ") && (trimmed.ends_with("... ok") || trimmed.ends_with("... ignored")) {
        return true;
    }
    // pytest verbose
    if trimmed.ends_with(" PASSED") || trimmed.contains(" PASSED [") {
        return true;
    }
    // Go test
    if trimmed.starts_with("=== RUN ") || trimmed.starts_with("--- PASS:") || trimmed.starts_with("ok  \t") {
        return true;
    }
    // Jest / Vitest
    if trimmed.starts_with("✓ ") || trimmed.starts_with("✔ ") || trimmed.starts_with("PASS ") {
        return true;
    }
    false
}

fn is_summary_or_diagnostic_line(trimmed: &str) -> bool {
    let lower = trimmed.to_ascii_lowercase();
    trimmed.starts_with("test result:")
        || trimmed.starts_with("Running ")
        || trimmed.starts_with("Doc-tests ")
        || trimmed.starts_with("Finished ")
        || trimmed.starts_with("warning:")
        || trimmed.starts_with("error")
        || lower.contains("passed")
        || lower.contains("failed")
        || lower.contains("skipped")
        || lower.contains("failures:")
        || lower.starts_with("tests:")
        || lower.starts_with("test suites:")
        || lower.starts_with("ran ")
        || trimmed == "OK"
}

fn fold_build_output(body: &str) -> String {
    let mut out = Vec::new();
    let mut folded = 0usize;

    for line in body.lines() {
        let t = line.trim();
        if is_build_progress_line(t) {
            folded += 1;
            continue;
        }
        if folded > 0 {
            out.push(format!("[smart-trim: folded {folded} build progress lines]"));
            folded = 0;
        }
        out.push(line.to_owned());
    }
    if folded > 0 {
        out.push(format!("[smart-trim: folded {folded} build progress lines]"));
    }
    out.join("\n")
}

fn fold_test_output(body: &str, succeeded: bool, compact_threshold: usize) -> String {
    let mut out = Vec::new();
    let mut folded_build = 0usize;
    let mut folded_pass = 0usize;

    let flush_counts = |out: &mut Vec<String>, fb: &mut usize, fp: &mut usize| {
        if *fb > 0 {
            out.push(format!("[smart-trim: folded {} build progress lines]", *fb));
            *fb = 0;
        }
        if *fp > 0 {
            out.push(format!("[smart-trim: folded {} passing test lines]", *fp));
            *fp = 0;
        }
    };

    for line in body.lines() {
        let t = line.trim();
        if is_build_progress_line(t) {
            folded_build += 1;
            continue;
        }
        if is_passing_test_line(t) {
            folded_pass += 1;
            continue;
        }
        if succeeded && body.len() > compact_threshold {
            // On passing test runs with large output, drop noisy chatter lines
            // while keeping summaries, warnings, and runner headers.
            if !t.is_empty() && !is_summary_or_diagnostic_line(t) && t.starts_with("running ") {
                // Keep `running N tests`
                flush_counts(&mut out, &mut folded_build, &mut folded_pass);
                out.push(line.to_owned());
                continue;
            }
        }
        flush_counts(&mut out, &mut folded_build, &mut folded_pass);
        out.push(line.to_owned());
    }
    flush_counts(&mut out, &mut folded_build, &mut folded_pass);
    out.join("\n")
}

fn fold_install_output(body: &str, succeeded: bool, compact_threshold: usize) -> String {
    if !succeeded || body.len() <= compact_threshold {
        return body.to_owned();
    }
    let lines: Vec<&str> = body.lines().collect();
    if lines.len() <= 24 {
        return body.to_owned();
    }
    let head = &lines[..5];
    let tail = &lines[lines.len() - 15..];
    let omitted = lines.len() - head.len() - tail.len();
    let mut out = Vec::with_capacity(21);
    out.extend(head.iter().copied());
    let marker = format!("[smart-trim: folded {omitted} install log lines]");
    out.push(&marker);
    out.extend(tail.iter().copied());
    out.join("\n")
}

/// Collapse 3+ consecutive blank lines and 4+ consecutive identical lines.
fn collapse_repetitions(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut blank_run = 0usize;
    let mut prev: Option<&str> = None;
    let mut repeat_count = 0usize;

    let flush_repeats = |out: &mut Vec<String>, repeat_count: &mut usize| {
        if *repeat_count >= 3 {
            out.push(format!("[smart-trim: previous line repeated {} more times]", *repeat_count));
        } else if *repeat_count > 0 {
            if let Some(last) = out.last().cloned() {
                for _ in 0..*repeat_count {
                    out.push(last.clone());
                }
            }
        }
        *repeat_count = 0;
    };

    for line in text.lines() {
        let trimmed_end = line.trim_end();
        if trimmed_end.is_empty() {
            flush_repeats(&mut out, &mut repeat_count);
            prev = None;
            blank_run += 1;
            if blank_run <= 1 {
                out.push(String::new());
            }
            continue;
        }
        blank_run = 0;

        if prev == Some(trimmed_end) {
            repeat_count += 1;
        } else {
            flush_repeats(&mut out, &mut repeat_count);
            out.push(trimmed_end.to_owned());
            prev = Some(trimmed_end);
        }
    }
    flush_repeats(&mut out, &mut repeat_count);
    out.join("\n")
}

fn head_lines_within(s: &str, budget: usize) -> &str {
    let mut end = budget.min(s.len());
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    match s[..end].rfind('\n') {
        Some(i) if i > 0 => &s[..=i],
        _ => &s[..end],
    }
}

fn tail_lines_within(s: &str, budget: usize) -> &str {
    let mut start = s.len().saturating_sub(budget);
    while !s.is_char_boundary(start) {
        start += 1;
    }
    match s[start..].find('\n') {
        Some(i) => &s[start + i + 1..],
        None => &s[start..],
    }
}

fn apply_cap(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_owned();
    }
    let marker_reserve = 160;
    let body_budget = max_bytes.saturating_sub(marker_reserve);
    let head_budget = body_budget * 7 / 10;
    let tail_budget = body_budget.saturating_sub(head_budget);
    let head = head_lines_within(text, head_budget);
    let tail = tail_lines_within(text, tail_budget);
    let omitted_bytes = text.len().saturating_sub(head.len() + tail.len());
    if omitted_bytes == 0 {
        return text.to_owned();
    }
    let omitted_lines = text
        .lines()
        .count()
        .saturating_sub(head.lines().count() + tail.lines().count());
    format!(
        "{head}\n[smart-trim: omitted {omitted_bytes} bytes (~{omitted_lines} lines) from {} bytes total. Narrow with grep/sed/offset if needed.]\n{tail}",
        text.len()
    )
}

/// Process a tool output. Returns `Some(rewritten)` only when meaningfully shortened or cleaned.
pub fn trim_output(
    tool_name: &str,
    command: Option<&str>,
    raw: &str,
    params: &TrimParams,
) -> Option<String> {
    if raw.is_empty() {
        return None;
    }
    // Never touch write/edit confirmations.
    if matches!(tool_name, "write_file" | "edit_file" | "apply_patch") {
        return None;
    }

    let cleaned = strip_ansi_and_cr(raw);
    let (header, body, exit_code) = split_shell_header(&cleaned);

    let kind = command.map(detect_command_kind).unwrap_or(CommandKind::Generic);
    let succeeded = exit_code == Some(0);

    let structured = match kind {
        CommandKind::Test => fold_test_output(body, succeeded, params.compact_threshold),
        CommandKind::Build => fold_build_output(body),
        CommandKind::Install => fold_install_output(body, succeeded, params.compact_threshold),
        CommandKind::Generic => {
            if body.len() > params.compact_threshold && body.contains("Compiling ") {
                fold_build_output(body)
            } else {
                body.to_owned()
            }
        }
    };

    let deduped = collapse_repetitions(&structured);
    let mut combined = String::with_capacity(header.len() + deduped.len());
    combined.push_str(header);
    combined.push_str(&deduped);

    let final_text = if combined.len() > params.max_bytes {
        // Keep shell header intact and cap only the body
        let body_cap = params.max_bytes.saturating_sub(header.len()).max(1024);
        let capped_body = apply_cap(&deduped, body_cap);
        format!("{header}{capped_body}")
    } else {
        combined
    };

    // Only emit a rewrite if we actually cleaned/shortened the output.
    if final_text == raw {
        None
    } else {
        Some(final_text)
    }
}
