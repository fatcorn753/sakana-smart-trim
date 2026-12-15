#!/usr/bin/env python3
"""Live A/B benchmark for @me/smart-trim on a realistic Rust cargo-test fix task.

Creates a Rust crate with 200 unit tests (2 intentionally failing) and runs
`cargo test` before and after fixing the 2 bugs in src/lib.rs.
"""
import json
import os
import shutil
import subprocess
import time

WORK = os.environ.get("AB_WORK", "/tmp/ab-sakana-smart-trim-rust")
RUNS = int(os.environ.get("AB_RUNS", "2"))

CARGO_TOML = """[package]
name = "trim_bench_crate"
version = "0.1.0"
edition = "2021"
"""

LIB_RS = r'''pub fn clamp(val: i32, lo: i32, hi: i32) -> i32 {
    // BUG 1: returns lo instead of hi when val > hi
    if val < lo {
        lo
    } else if val > hi {
        lo
    } else {
        val
    }
}

pub fn normalize_slug(text: &str) -> String {
    // BUG 2: forgets to trim leading/trailing hyphens
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in text.trim().to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_dash = false;
        } else if !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    macro_rules! gen_ok_tests {
        ($($name:ident => $n:expr),* $(,)?) => {
            $(
                #[test]
                fn $name() {
                    assert_eq!(clamp($n, 0, 500), $n);
                }
            )*
        };
    }

    gen_ok_tests!(
        case_001 => 1, case_002 => 2, case_003 => 3, case_004 => 4, case_005 => 5,
        case_006 => 6, case_007 => 7, case_008 => 8, case_009 => 9, case_010 => 10,
        case_011 => 11, case_012 => 12, case_013 => 13, case_014 => 14, case_015 => 15,
        case_016 => 16, case_017 => 17, case_018 => 18, case_019 => 19, case_020 => 20,
        case_021 => 21, case_022 => 22, case_023 => 23, case_024 => 24, case_025 => 25,
        case_026 => 26, case_027 => 27, case_028 => 28, case_029 => 29, case_030 => 30,
        case_031 => 31, case_032 => 32, case_033 => 33, case_034 => 34, case_035 => 35,
        case_036 => 36, case_037 => 37, case_038 => 38, case_039 => 39, case_040 => 40,
        case_041 => 41, case_042 => 42, case_043 => 43, case_044 => 44, case_045 => 45,
        case_046 => 46, case_047 => 47, case_048 => 48, case_049 => 49, case_050 => 50,
        case_051 => 51, case_052 => 52, case_053 => 53, case_054 => 54, case_055 => 55,
        case_056 => 56, case_057 => 57, case_058 => 58, case_059 => 59, case_060 => 60,
        case_061 => 61, case_062 => 62, case_063 => 63, case_064 => 64, case_065 => 65,
        case_066 => 66, case_067 => 67, case_068 => 68, case_069 => 69, case_070 => 70,
        case_071 => 71, case_072 => 72, case_073 => 73, case_074 => 74, case_075 => 75,
        case_076 => 76, case_077 => 77, case_078 => 78, case_079 => 79, case_080 => 80,
        case_081 => 81, case_082 => 82, case_083 => 83, case_084 => 84, case_085 => 85,
        case_086 => 86, case_087 => 87, case_088 => 88, case_089 => 89, case_090 => 90,
        case_091 => 91, case_092 => 92, case_093 => 93, case_094 => 94, case_095 => 95,
        case_096 => 96, case_097 => 97, case_098 => 98, case_099 => 99, case_100 => 100,
        case_101 => 101, case_102 => 102, case_103 => 103, case_104 => 104, case_105 => 105,
        case_106 => 106, case_107 => 107, case_108 => 108, case_109 => 109, case_110 => 110,
        case_111 => 111, case_112 => 112, case_113 => 113, case_114 => 114, case_115 => 115,
        case_116 => 116, case_117 => 117, case_118 => 118, case_119 => 119, case_120 => 120,
        case_121 => 121, case_122 => 122, case_123 => 123, case_124 => 124, case_125 => 125,
        case_126 => 126, case_127 => 127, case_128 => 128, case_129 => 129, case_130 => 130,
        case_131 => 131, case_132 => 132, case_133 => 133, case_134 => 134, case_135 => 135,
        case_136 => 136, case_137 => 137, case_138 => 138, case_139 => 139, case_140 => 140,
        case_141 => 141, case_142 => 142, case_143 => 143, case_144 => 144, case_145 => 145,
        case_146 => 146, case_147 => 147, case_148 => 148, case_149 => 149, case_150 => 150,
        case_151 => 151, case_152 => 152, case_153 => 153, case_154 => 154, case_155 => 155,
        case_156 => 156, case_157 => 157, case_158 => 158, case_159 => 159, case_160 => 160,
        case_161 => 161, case_162 => 162, case_163 => 163, case_164 => 164, case_165 => 165,
        case_166 => 166, case_167 => 167, case_168 => 168, case_169 => 169, case_170 => 170,
        case_171 => 171, case_172 => 172, case_173 => 173, case_174 => 174, case_175 => 175,
        case_176 => 176, case_177 => 177, case_178 => 178, case_179 => 179, case_180 => 180,
        case_181 => 181, case_182 => 182, case_183 => 183, case_184 => 184, case_185 => 185,
        case_186 => 186, case_187 => 187, case_188 => 188, case_189 => 189, case_190 => 190,
        case_191 => 191, case_192 => 192, case_193 => 193, case_194 => 194, case_195 => 195,
        case_196 => 196, case_197 => 197, case_198 => 198
    );

    #[test]
    fn test_clamp_upper_bound() {
        assert_eq!(clamp(150, 0, 100), 100);
    }

    #[test]
    fn test_normalize_slug_trims_hyphens() {
        assert_eq!(normalize_slug("  Hello, World!!  "), "hello-world");
    }
}
'''

PROMPT = (
    "まず `cargo test --color=always` を実行して失敗しているテストを確認し、"
    "src/lib.rs のバグを修正したうえで再度 `cargo test --color=always` を実行して全200テスト通過を確認してください。"
)

BASE_CFG = """[runtime.tool_activation.modules]
"@me/code-nav" = false

[runtime.middleware_activation.modules]
"@me/batch-hint" = false
"@me/dev-gate" = false
"@me/ctx-diet" = false
"@me/dedup-read" = false
"@fatcorn753/loop-guard" = false
"""

env = os.environ.copy()
env["PATH"] = os.path.expanduser("~/.cargo/bin") + ":" + env.get("PATH", "")

os.makedirs(f"{WORK}/results", exist_ok=True)
order = []
for i in range(1, RUNS + 1):
    order.extend([("off", i), ("on", i)])

for arm, i in order:
    out_path = f"{WORK}/results/{arm}{i}.json"
    if os.path.exists(out_path):
        print(f"skip existing {arm}{i}", flush=True)
        continue
    d = f"{WORK}/ws-{arm}{i}"
    shutil.rmtree(d, ignore_errors=True)
    os.makedirs(f"{d}/src")
    with open(f"{d}/Cargo.toml", "w") as f:
        f.write(CARGO_TOML)
    with open(f"{d}/src/lib.rs", "w") as f:
        f.write(LIB_RS)
    subprocess.run(["git", "init", "-q"], cwd=d, check=True)
    os.makedirs(f"{d}/.sakana", exist_ok=True)
    cfg = BASE_CFG + f'"@me/smart-trim" = {"true" if arm == "on" else "false"}\n'
    with open(f"{d}/.sakana/config.toml", "w") as f:
        f.write(cfg)

    t0 = time.time()
    p = subprocess.run(
        ["sakana", "exec", "--permission-mode", "workspace-write", "--json", PROMPT],
        cwd=d,
        env=env,
        capture_output=True,
        text=True,
        timeout=600,
    )
    elapsed = round(time.time() - t0, 1)

    verify = subprocess.run(
        ["cargo", "test", "-q"], cwd=d, env=env, capture_output=True, text=True
    )
    passed_all = verify.returncode == 0

    usage = None
    for line in p.stdout.splitlines():
        try:
            e = json.loads(line)
        except Exception:
            continue
        if e.get("type") == "turn.completed":
            usage = e.get("usage")

    cost = None
    uncached = None
    if usage:
        uncached = usage["input_tokens"] - usage.get("cached_input_tokens", 0)
        cached = usage.get("cached_input_tokens", 0)
        out_tok = usage.get("output_tokens", 0)
        cost = round((uncached * 1.0 + cached * 0.1 + out_tok * 4.5) / 1e6, 5)

    rec = {
        "arm": arm,
        "run": i,
        "sec": elapsed,
        "usage": usage,
        "uncached_input": uncached,
        "passed_all": passed_all,
        "cost_usd": cost,
        "rc": p.returncode,
    }
    with open(out_path, "w") as f:
        json.dump(rec, f, ensure_ascii=False, indent=2)
    print(json.dumps(rec, ensure_ascii=False), flush=True)
