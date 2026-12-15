# sakana-smart-trim

[Sakana Code](https://github.com/SakanaAI/SakanaCode) 向けの出力クリーニング＆構造化圧縮 WASM ミドルウェア（`middleware.wasm_module`）です。

`tool.after_execute`（`priority = -150`、`@std/output-limit` の `-200` より手前）で動作し、**ツール出力が会話履歴に入る前に** ANSI エスケープ・`\r` 進捗バー・大量のビルド進捗や PASS テスト行を圧縮します。過去の履歴を書き換えないため、**prompt cache の接頭辞を壊しません**。

## 仕組み

1. **ANSI & `\r` クリーニング**: CSI/OSC エスケープシーケンスを除去し、`\r` による進捗バー上書きを端末表示どおり最終状態のみに解決。
2. **コマンド種別ごとの構造化圧縮**（`bash` 先頭の `exit code N` / `elapsed X.Xs` は常に保持）：
   - **テスト** (`cargo test`, `pytest`, `jest`, `vitest`, `go test`, `unittest` 等): ビルド進捗と個別 PASS 行を折りたたみ、サマリと失敗詳細（`FAILED` / `AssertionError` / `failures:`）を優先保持。
   - **ビルド・Lint** (`cargo build/check/clippy`, `tsc`, `eslint`, `ruff`, `mypy` 等): `Compiling` / `Downloading` 進捗を件数に集約し、`error` / `warning` を保持。
   - **パッケージ導入** (`npm/pnpm/yarn/pip/uv/cargo fetch`): 成功時の長大ログを先頭＋末尾サマリに圧縮。
3. **重複行折りたたみ & セーフティキャップ**: 連続する同一行を集約し、`max_bytes`（既定 18,000 B）超過時のみ行境界で先頭 70% + 末尾 30% に切り詰め。`write_file` / `edit_file` / `apply_patch` は対象外。

## 実測データ

### 1. 実タスク A/B 計測（`sakana exec --json`, `fugu-max-v2.0`）

題材: 200 テスト中 2 件が失敗する Rust クレートで `cargo test --color=always` を実行し、`src/lib.rs` のバグ 2 件を修正して全 200 テスト通過まで確認させるタスク（`workspace-write`, 各 2 回交互実行, 他のカスタム middleware はすべて OFF）。
単価: 入力 $1.00 / cache 読み出し $0.10 / 出力 $4.50（per 1M tokens）。

| 指標 | 無効 (2回平均) | 有効 `@me/smart-trim` (2回平均) | 変化 |
|---|---:|---:|---:|
| 総入力トークン | 44,436 | 35,155 | **-20.9%** |
| 最終コンテキスト (`context_tokens`) | 12,177 | 8,459 | **-30.5%** |
| 未キャッシュ入力 (2回目ウォームキャッシュ時) | 8,164 | 4,242 | **-48.0%** |
| 費用 (2回平均) | $0.0186 | $0.0166 | **-10.7%** |
| 費用 (2回目ウォームキャッシュ時) | $0.0171 | $0.0115 | **-33.2%** |
| 全200テスト通過 | 2/2 | 2/2 | 変化なし |

### 2. 単体出力圧縮率（`tests/bench_savings.rs`）

- `cargo test`（60クレートビルド + 120件 PASS + ANSI）: 8,971 B → 229 B (**-97.4%**)
- `cargo test`（120件中 2件 FAIL）: 4,430 B → 344 B (**-92.2%**, 失敗・assertion 詳細 100% 保持)
- `npm install`（ANSI + `\r` 進捗バー 200回 + 80パッケージ）: 10,424 B → 531 B (**-94.9%**)

## インストール

```sh
git clone https://github.com/fatcorn753/sakana-smart-trim.git
cd sakana-smart-trim
./install.sh
sakana module list   # @me/smart-trim が enabled なら導入済み
```

プロジェクト単位で無効化する場合（`.sakana/config.toml`）：

```toml
[runtime.middleware_activation.modules]
"@me/smart-trim" = false
```

## ソースからビルド・テスト

```sh
cargo test --offline
./build.sh
sakana module check ./manifest.toml
```

再現ベンチマーク:

```sh
python3 bench/ab_trim.py
```

## ライセンス

Apache-2.0（非公式コミュニティプラグイン）。
