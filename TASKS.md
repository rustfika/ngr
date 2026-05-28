# ngr · Phase 1 任务清单

> 与 Playbook §4 Phase 1（M2-M4，12 周）对应。每个 task 标了预计工时与依赖。
> 工时按"业余夜 1h + 周末 4h" 节奏估算，整体 ~10-12h/周。

---

## 双周 1（W7-W8）— Scaffolding & Capture

| ID | 任务 | 工时 | 依赖 |
|---|---|---|---|
| T1.1 | obs/ workspace 初始化 + 7 个 lib crate `cargo new` + Cargo.toml 互引 | 2h | — |
| T1.2 | ngr 仓库初始化 + Cargo.toml + 占位 main.rs（`Cli::parse` 跑通） | 1h | T1.1 |
| T1.3 | obs-core: Timestamp / FlowKey / L4Proto / Direction | 3h | T1.1 |
| T1.4 | obs-core: NetEvent / L7Event / TcpFlags 全部类型 + serde 测试 | 4h | T1.3 |
| T1.5 | obs-capture: Capturer trait + RawPacket | 2h | T1.3 |
| T1.6 | obs-capture::libpcap_backend: `PcapCapturer` MVP（线程 + channel） | 6h | T1.5 |
| T1.7 | obs-capture: `set_filter` 重构进 `open_with(iface, filter)` | 2h | T1.6 |
| T1.8 | obs-capture: `from_file()` 支持 pcap 回放 | 2h | T1.6 |
| T1.9 | ngr main.rs: 用 obs-capture 抓包，把每个 raw packet 五元组打到 stderr 验证 pipeline | 2h | T1.6, T1.2 |

**双周末验收**：`sudo target/debug/ngr "" -i lo --bpf "tcp" -vv` 能在另一个终端 `curl localhost:8080` 时打印 TCP 五元组。✅ 即过关。

---

## 双周 2（W9-W10）— TCP Reassembly

| ID | 任务 | 工时 | 依赖 |
|---|---|---|---|
| T2.1 | obs-decode crate 骨架 + DecodeConfig | 1h | T1.4 |
| T2.2 | obs-decode::l234: L2-L4 parse (etherparse 包装) + UDP 直通 | 4h | T2.1 |
| T2.3 | obs-decode::tcp_reassembler: DirectionBuf + ingest 核心算法 | 6h | T2.2 |
| T2.4 | tcp_reassembler: wraparound + 乱序段缓存 + max_buf_bytes 限流 | 4h | T2.3 |
| T2.5 | tcp_reassembler: FIN / RST 状态 + FlowClosed/FlowDropped emit | 3h | T2.4 |
| T2.6 | fixtures: 构造 5 个 pcap（顺序、乱序、重传、RST、超限） | 4h | T2.5 |
| T2.7 | snapshot tests: 每个 fixture 喂进 reassembler，对比 yaml | 3h | T2.6 |
| T2.8 | ngr main.rs: 把 reassembled payload 喂给 regex 匹配，输出 stdout | 2h | T2.5, T1.9 |

**双周末验收**：`ngr "GET /api" --read tests/fixtures/http1-reorder.pcap` 即使包乱序也能匹配到。

---

## 双周 3（W11-W12）— HTTP/1 + HTTP/2

| ID | 任务 | 工时 | 依赖 |
|---|---|---|---|
| T3.1 | obs-decode::l7::http1: `httparse` 包装 + state machine | 4h | T2.5 |
| T3.2 | obs-decode::l7::http2: frame parser（SETTINGS/HEADERS/DATA/RST_STREAM/GOAWAY） | 8h | T2.5 |
| T3.3 | obs-decode::l7::http2: HPACK 解压（`hpack` crate） | 3h | T3.2 |
| T3.4 | obs-decode::l7::dns: query + response 解析（UDP 直通） | 4h | T2.2 |
| T3.5 | obs-decode::l7::tls_handshake: ClientHello / ServerHello 解析 + SNI + JA3 | 5h | T2.5 |
| T3.6 | obs-decode::l7::raw: 兜底 emit | 1h | T2.5 |
| T3.7 | obs-decode: L7Dispatcher（端口启发式） | 2h | T3.1, T3.2, T3.4, T3.5 |
| T3.8 | obs-render: Renderer trait + HumanRenderer 基础 + JsonRenderer | 5h | T1.4 |
| T3.9 | ngr: human / ndjson 输出 wiring | 2h | T3.8 |
| T3.10 | fixtures: HTTP/1 simple, HTTP/2 h2c, DNS mixed, TLS handshake | 4h | T3.1-T3.5 |
| T3.11 | snapshot tests for 上面 4 个 fixtures | 3h | T3.10 |

**双周末验收**：`ngr "POST" --read tests/fixtures/http2-h2c.pcap -o ndjson | jq` 能解出 HTTP/2 method=POST 的事件。

---

## 双周 4（W13-W14）— TLS Keylog Decryption（杀手锏）

| ID | 任务 | 工时 | 依赖 |
|---|---|---|---|
| T4.1 | obs-tls 骨架 + KeyLog::load + parse NSS keylog 格式 | 4h | T1.3 |
| T4.2 | obs-tls::KeyLog::watch（notify crate 监听文件追加） | 3h | T4.1 |
| T4.3 | obs-tls::kdf: HKDF-Expand-Label | 3h | T4.1 |
| T4.4 | obs-tls::aead: AES-128-GCM + nonce XOR seq | 3h | T4.3 |
| T4.5 | obs-tls::aead: ChaCha20-Poly1305 | 2h | T4.3 |
| T4.6 | obs-tls::record: TlsDecryptor state machine（5字节头 → length → body → decrypt） | 6h | T4.4 |
| T4.7 | obs-tls::record: KeyUpdate handling | 2h | T4.6 |
| T4.8 | obs-decode 集成 obs-tls（ClientHello 后挂 decryptor） | 4h | T3.5, T4.6 |
| T4.9 | fixture: curl --http2 --tls13 抓的 pcap + sslkeylog.txt + expected.yaml | 4h | T4.8 |
| T4.10 | ngr: `--tls --keylog` CLI wiring + 错误信息 UX | 2h | T4.8 |
| T4.11 | e2e test: 启动 hyper HTTP/2 server + 用 curl + SSLKEYLOGFILE 抓，跑 ngr 验明文 | 3h | T4.10 |

**双周末验收**：`SSLKEYLOGFILE=/tmp/k.log curl --http2 https://httpbin.org/get` 同时跑 `ngr "Host:" --tls --keylog /tmp/k.log` 能看到明文 `Host: httpbin.org`。

---

## 双周 5（W15-W16）— TUI Mode

| ID | 任务 | 工时 | 依赖 |
|---|---|---|---|
| T5.1 | obs-tui 骨架 + App trait + crossterm event loop | 3h | — |
| T5.2 | obs-tui::FlowListWidget（可滚动列表） | 5h | T5.1 |
| T5.3 | obs-tui::HexDumpPane | 3h | T5.1 |
| T5.4 | obs-tui::StatusBar + KeybindingOverlay | 2h | T5.1 |
| T5.5 | ngr: `--tui` mode wiring（async task → mpsc → UI） | 6h | T5.2-T5.4, T4.10 |
| T5.6 | TUI snapshot tests（TestBackend） | 3h | T5.5 |
| T5.7 | dogfood：连续跑 ngr 1 周 in tui mode 自己用，记录 UX 问题 | — | T5.5 |

---

## 双周 6（W17-W18）— Benchmarks, Docs, Release Prep

| ID | 任务 | 工时 | 依赖 |
|---|---|---|---|
| T6.1 | benches/vs_ngrep.rs：criterion 测套件 | 4h | 所有上面 |
| T6.2 | 跑 benchmark vs ngrep 1.47 on CAIDA traces，输出 PNG 图 | 4h | T6.1 |
| T6.3 | README 完工：第一屏 asciinema gif + benchmark 图 | 3h | T6.2 |
| T6.4 | DESIGN.md / TASKS.md / 文档站（mdBook） | 4h | — |
| T6.5 | cargo-dist 配置 + GitHub release workflow | 3h | — |
| T6.6 | install.sh 脚本 + homebrew tap 占位 | 2h | T6.5 |
| T6.7 | rc1 release：发 0.1.0-rc1，邀请 5-10 个 alpha tester | — | T6.5 |
| T6.8 | 24h fuzz on tcp_reassembler / http2 / dns / tls_record | — | — |
| T6.9 | rc1 反馈消化 + rc2 | — | T6.7 |
| T6.10 | **0.1.0 GA release** + Show HN | — | T6.9 |

---

## 退路与裁剪策略

如果时间不够，按以下顺序砍：

1. **第一刀**：砍 TUI（T5.x 全套）。`--tui` 改成"coming soon"，Phase 1 还能发布。
2. **第二刀**：砍 HTTP/2 frame parser，只保 HTTP/1。差异化故事弱很多但能发布。
3. **第三刀**：砍 TLS keylog decryption。这是最大杀手锏，砍掉就只能靠"现代 ngrep"故事。
   - 如果走到这一步，**建议推迟发布而不是砍它**——TLS 解密是 ngr 90% 的市场价值。

## 关键风险点

- **T2.3-2.4 TCP reassembly**：最容易 over-engineer。**严格按 §3.1-3.4 实现，不要发明新算法**。
- **T3.2 HTTP/2 frame parser**：剥离 `h2` 比想象中麻烦。如果卡 > 12h，考虑直接 vendor `h2::frame` 模块的代码。
- **T4.6 TLS record decryption**：第一次写 AEAD nonce 容易出错。**先用一个 RFC 8448 的 test vector 验证 KDF 链路正确，再喂真实 pcap**。
- **fixtures 制作**：用 `scapy` 在 Python 里构造 pcap 比用真实流量靠谱（确定性、可复现）。

## 完成定义（Definition of Done）

每个 task 完成需要满足：
- [ ] 代码合并到 `main`
- [ ] 单元测试覆盖核心路径
- [ ] 公开 API 有 rustdoc
- [ ] `clippy --all -- -D warnings` 干净
- [ ] CHANGELOG.md 加一行
