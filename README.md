# sakana-smart-trim

[Sakana Code](https://github.com/SakanaAI/SakanaCode) 向けの出力クリーニング＆構造化圧縮 WASM ミドルウェア（`middleware.wasm_module`）です。

`tool.after_execute`（`priority = -150`、`@std/output-limit` の `-200` より手前）で動作し、**ツール出力が会話履歴に入る前に** ANSI エスケープ・`\r` 進捗バー・大量のビルド進捗や PASS テスト行を圧縮します。過去の履歴を書き換えないため、prompt cache の接頭辞を壊しません。

## 効く範囲・効かない範囲（先に結論）

- **効く作業**: `cargo test` / `cargo clippy` / `pytest` / `npm install` など、**テスト PASS 行・ビルド進捗・ANSI カラーが多い作業**。実測（Rust 200 テスト修正＋機能追加, n=3）では、モデル呼び出し回数を増やさずにツール出力を -70.0%、費用を **-33.2%** 削減しました（無効側のばらつきを大きく超える差）。
- **効かない作業**: 通常のファイル全文読みや、出力が小さい編集作業。既定の `max_bytes = 200000` ではほぼ素通しになるため効果はありません（逆効果も確認されていません）。
- **注意（`max_bytes` の設定）**: v0.1.0 の初期値 `max_bytes = 18000` は、大きいファイルを全文読む作業で出力を途中で切ってしまい、モデルの取り直しが増えて費用が **+22〜+47% 悪化** しました。現行の既定値は **`max_bytes = 200000`** とし、盲目的な先頭＋末尾カットを避けて「明確なノイズ除去・構造化圧縮」に専念する設定にしています。

## 仕組み

1. **ANSI & `\r` クリーニング**: CSI/OSC エスケープシーケンスを除去し、`\r` による進捗バー上書きを最終状態のみに解決。
2. **コマンド種別ごとの構造化圧縮**（`bash` 先頭の `exit code N` / `elapsed X.Xs` は常に保持）：
   - **テスト** (`cargo test`, `pytest`, `jest`, `vitest`, `go test`, `unittest` 等): ビルド進捗と個別 PASS 行を折りたたみ、サマリと失敗詳細（`FAILED` / `AssertionError` / `failures:`）を優先保持。
   - **ビルド・Lint** (`cargo build/check/clippy`, `tsc`, `eslint`, `ruff`, `mypy` 等): `Compiling` / `Downloading` 進捗を件数に集約し、`error` / `warning` を保持。
   - **パッケージ導入** (`npm/pnpm/yarn/pip/uv/cargo fetch`): 成功時の長大ログを先頭＋末尾サマリに圧縮。
3. **重複行折りたたみ**: 連続する同一行を集約。`write_file` / `edit_file` / `apply_patch` は対象外。

## 実測データ（`sakana exec --json`, `fugu-max-v2.0`）

単価はすべて 100 万トークンあたり 入力 $1.00 / cache 読み出し $0.10 / 出力 $4.50 で算出。対象外のカスタム middleware はすべて `false` にして交互実行。

### 1. 本来の用途：テスト＋ビルド＋clippy 反復作業（n=3, `max_bytes = 200000`）

題材: 200 テスト中 2 件が失敗する Rust クレートで `cargo test --color=always` → バグ 2 件修正 → テスト再実行 → 新関数＋3 テスト追加 → `cargo clippy --all-targets --color=always` & `cargo test --color=always` で全 203 テスト通過を確認（`workspace-write`）。

| 指標 | 無効 (n=3) | 有効 `@me/smart-trim` (n=3) | 変化 |
|---|---:|---:|---:|
| 費用（平均 ± SD） | $0.03461 ± $0.00521<br>($0.04055 / $0.03251 / $0.03078) | $0.02313 ± $0.00061<br>($0.02307 / $0.02377 / $0.02256) | **-33.2%** |
| モデル呼び出し回数 | [8, 8, 8] | [8, 8, 8] | 変化なし（取り直し 0） |
| 発動回数（tool 本文 `[smart-trim:`） | [0, 0, 0] | [4, 4, 4] | 毎回確実に発動 |
| ツール出力合計（平均） | 24,601 B | 7,386 B | **-70.0%** |
| 最終コンテキスト (`context_tokens`) | 15,045 | 9,227 | **-38.7%** |
| 全 203 テスト通過 | 3/3 | 3/3 | 変化なし |

### 2. 他ワークロードでの比較（参考・n=3）

| 題材 | 設定 | 無効（平均） | 有効（平均） | 備考 |
|---|---|---:|---:|---|
| 13 ファイル全文読み（約 36 万 B） | `max_bytes = 18000`（旧既定） | $0.218 | $0.321 (**+47%**) | 呼び出し 36/35/19 回に増加。盲目カットで逆効果 |
| 13 ファイル全文読み（約 36 万 B） | `max_bytes = 200000`（現行既定） | $0.254 | $0.251 (-1%) | 差なし（逆効果なし） |
| 小規模編集（5 モジュール 10 関数） | `max_bytes = 18000` | $0.052 | $0.038 | 無効側のばらつきが大きく判別不能（未発動の別プラグインでも -37% 相当の揺れ） |

> 注意: 無効側の費用は題材によって約 10〜20% ばらつきます。n=3 で明確に効果を確認できたのは「テスト・ビルド出力が多い作業」のみです。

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

## ソースからビルド・テスト・再現

```sh
cargo test --offline
./build.sh
sakana module check ./manifest.toml
python3 bench/ab_trim.py   # n=3 再現ベンチマーク
```

## ライセンス

Apache-2.0（非公式コミュニティプラグイン）。
