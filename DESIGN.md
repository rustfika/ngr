# ngr · Design

## 1. 产品定位

**对标**：ngrep（1990 年代 C 工具，"网络层的 grep"）。
**痛点**：ngrep 不做 TCP 重组（跨包匹配会漏）、不解密 HTTPS、不支持 JSON、几乎不再维护。
**`ngr` 的差异化**：
1. TCP 流重组（标配，避开 ngrep 的祖传 bug）
2. HTTPS / HTTP-2 解密（通过 SSLKEYLOGFILE）—— **唯一杀手锏**
3. JSON / NDJSON 输出
4. 现代彩色 + 对齐输出 + 可选 TUI

## 2. CLI 设计

### 2.1 基础

```
ngr [OPTIONS] <PATTERN>

  PATTERN: rust regex::bytes 正则；空串匹配所有
```

### 2.2 主要 flag

| flag | 作用 |
|---|---|
| `-i, --iface <NAME>` | 网卡名（默认 `any`） |
| `--bpf <EXPR>` | tcpdump 风格过滤表达式 |
| `--tls` | 启用 TLS 解密（需要 SSLKEYLOGFILE 或 `--keylog`） |
| `--keylog <PATH>` | 显式指定 keylog 文件（覆盖 env） |
| `-o, --output <FMT>` | `human` (默认) / `json` / `ndjson` / `pcapng` |
| `--direction <DIR>` | `c2s` / `s2c` / `both`（默认 both） |
| `--tui` | 交互式 TUI |
| `-v` / `-vv` | 增加日志详细度 |
| `--snaplen <N>` | 抓包最大长度（默认 65535） |
| `--max-payload <N>` | 每事件 payload 上限（默认 1MB） |
| `--no-color` / `--color always/never/auto` | 颜色控制 |
| `--read <PATH>` | 不抓网卡，读 pcap/pcapng 文件回放 |
| `--write <PATH>` | 同时写 pcapng（捕获 + grep 同步） |

### 2.3 退出码

| Code | 含义 |
|---|---|
| 0 | 至少匹配到一个事件 |
| 1 | 正常终止但无匹配 |
| 2 | 参数错误 |
| 3 | capture 失败（权限 / 接口不存在） |
| 4 | keylog 文件无法读取 |

学 grep 的语义。

## 3. 数据流

```text
        ┌──────────────────┐
 BPF ──►│   obs-capture    │
        │  (libpcap/eBPF)  │
        └────────┬─────────┘
                 │ RawPacket
                 ▼
        ┌──────────────────┐
        │   obs-decode     │
        │  (TCP reasm +    │◄── obs-tls keylog
        │   HTTP/TLS L7)   │
        └────────┬─────────┘
                 │ NetEvent
                 ▼
        ┌──────────────────┐
        │  ngr match       │
        │  regex on payload│
        └────────┬─────────┘
                 │ matched NetEvent
                 ▼
        ┌──────────────────┐
        │   obs-render     │
        │  (human/JSON/    │
        │   ndjson/pcapng) │
        └──────────────────┘
```

`ngr` 自己**只**做 match + 编排，所有重活在 `obs-*`。

## 4. 匹配语义

### 4.1 什么 payload 被匹配？

- `NetEvent::Reassembled { payload, .. }` 的 `payload` 字段（完整 TCP 流重组后切片）
- `NetEvent::Packet { l7: Some(L7Event::TlsDecrypted { payload, .. }) }` 的 payload
- HTTP headers 也被 grep（拼成 `name: value\n` 后参与匹配）

### 4.2 不被匹配的

- `Packet` 事件的二进制头部（不参与，用 BPF 过滤即可）
- DNS 响应（除非 future flag `--dns`）

### 4.3 多行匹配

regex 用 `(?s)` 启用 `.` 跨换行。Phase 1 默认开启 dot-matches-newline；高级用户可加 `(?-s)` 关闭。

## 5. 输出契约

### human

```
2026-05-28T10:11:12.345  CLIENT→SERVER  10.0.0.5:42312 → 10.0.0.10:443  HTTP/2 stream=1
  ↳ GET /api/users
    host: example.com
    authorization: Bearer ey...
    [MATCH at offset 4: "GET /api"]
```

### json

```json
{
  "kind": "reassembled",
  "ts": "2026-05-28T10:11:12.345Z",
  "flow": {...},
  "dir": "AtoB",
  "l7": { "proto": "http_request", "method": "GET", "path": "/api/users", ... },
  "match": {
    "offset": 4,
    "length": 8,
    "captured": "GET /api"
  }
}
```

`match` 字段是 ngr 添加的，标明命中位置和长度。

## 6. TUI 设计（Phase 1 W15-16）

布局：

```
┌─────────────────────────────────────────────────────────────┐
│ ngr "GET /api" --tls          packets: 12,348  matches: 47  │
├─────────────────────────────────────────────────────────────┤
│ ▶ 10.0.0.5:42312 → 10.0.0.10:443   h2  124KB  17 matches    │
│   10.0.0.5:42313 → 10.0.0.20:443   h2   80KB   8 matches    │
│   ...                                                       │
├─────────────────────────────────────────────────────────────┤
│ Flow detail:                                                │
│   stream 1: GET /api/users  host=example.com   200 OK       │
│   stream 3: GET /api/posts  host=example.com   200 OK       │
│   ...                                                       │
│   [hex dump of selected stream]                             │
├─────────────────────────────────────────────────────────────┤
│ [q] quit  [j/k] navigate  [Enter] drill  [/] search  [?] help│
└─────────────────────────────────────────────────────────────┘
```

ratatui app 状态 + crossterm event loop，参考 `obs-tui::App`。

## 7. 性能预算

| 场景 | 目标 |
|---|---|
| 1 Gbps 直通流量 + 正则匹配 | dropped_by_kernel < 0.1% |
| 同等流量、同等结果，CPU 占用 | ≤ ngrep 的 50% |
| TLS 解密开启 + 100 MB/s HTTPS | dropped < 1% |
| TUI 模式刷新 | 10 fps，CPU < 10% |

实际跑 benchmark 时记录 `/usr/bin/time -v` 全套指标。

## 8. 测试策略

### 8.1 unit
- regex 模糊匹配测试
- match offset 正确性
- direction filter 正确性

### 8.2 integration（`tests/integration.rs`）
用 `assert_cmd` + `pcap::Capture::from_file()` 回放：

```rust
#[test]
fn matches_http_get_in_reassembled_stream() {
    let output = Command::cargo_bin("ngr").unwrap()
        .args(&["GET /api", "--read", "tests/fixtures/http1-simple.pcap", "-o", "ndjson"])
        .output()?;
    let lines: Vec<_> = String::from_utf8(output.stdout)?.lines().collect();
    assert_eq!(lines.len(), 1);
    let v: serde_json::Value = serde_json::from_str(lines[0])?;
    assert_eq!(v["match"]["captured"], "GET /api");
}
```

### 8.3 e2e
- 起一个 nginx + curl 流量发生器，跑 ngr，看是否匹配预期。
- 起一个 HTTP/2 server（hyper-based），同样。
- TLS：用 `SSLKEYLOGFILE=$PWD/k.log curl --http2 https://...`，跑 `ngr --tls --keylog k.log`。

### 8.4 fuzz
- 喂 ngr 随机字节作为 `--read` 输入；不应 panic。
- 喂 ngr 病态正则；应 reject 并返回 exit code 2。

## 9. 错误处理 UX

| 错误 | 用户看到 |
|---|---|
| 没权限抓包 | `error: cannot open interface eth0: permission denied. Try: sudo ngr ... or grant cap_net_raw (setcap cap_net_raw=ep $(which ngr))` |
| BPF 表达式错误 | 直接喷 libpcap 错误 + 把表达式高亮显示哪里出错（如果能 parse） |
| keylog 文件不存在 | `error: SSLKEYLOGFILE path ./missing.log does not exist. Did you set SSLKEYLOGFILE in the traffic-generating process?` |
| Ctrl-C | 干净退出 + 打印 final stats（matches / packets / dropped） |

错误信息友好度是 vs ngrep 的隐藏加分项。

## 10. 不在范围内

- ❌ Active TLS interception / MITM（这是攻击工具，本工具坚决不做）
- ❌ 流量改写 / 注入
- ❌ Layer 7 模板匹配（HTTP-only 关注 keyword，不做协议级 assertion）
- ❌ 数据持久化数据库（用 `-o ndjson | vector` 等方案）
