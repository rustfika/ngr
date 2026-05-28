# ngr · Benchmark Plan

> 发布时这是最重要的传播素材。社区只信数字。

## 1. 三条铁律

1. **场景真实**：用 CAIDA / MAWI 公开 trace 或者真实生产 pcap。**不要造**。
2. **对照公平**：ngrep 用其**最优**参数（不是 default），明示版本、内核、CPU、网卡。
3. **多维度展示**：throughput + CPU% + RSS + p99 packet latency + dropped。

## 2. 测试矩阵

| 场景 | 输入 | 期望 |
|---|---|---|
| **B1: 简单匹配** | `tcpreplay -i lo equinix-chicago.dirA.20140320-130000.pcap` (1Gbps) | ngr ≥ 2x faster than ngrep |
| **B2: 复杂正则** | 同上，pattern = `^(GET\|POST) .+\.(php\|asp)` | ngr ≥ 2x faster |
| **B3: 跨包匹配** | 自构造 pcap（HTTP 请求横跨 3 个 segment） | ngrep MISS，ngr HIT |
| **B4: HTTP/2 匹配** | grpcurl 抓的 pcap | ngrep MISS（不懂 h2），ngr HIT |
| **B5: HTTPS 匹配** | curl --http2 + SSLKEYLOGFILE 抓的 pcap | ngrep MISS，ngr HIT |
| **B6: 高包速** | tcpreplay --pps=100000 | ngr dropped < 1%，ngrep dropped > 10% |
| **B7: 内存压测** | 长时间运行（10w flows） | RSS < 1GB |

B3/B4/B5 是**功能差异**测试（"ngrep 根本做不到"），最有说服力。
B1/B2/B6 是**性能差异**。
B7 是**稳定性**。

## 3. 硬件 / 环境基线

- AWS m6i.xlarge（4 vCPU / 16 GB / Linux 6.6 / Ubuntu 24.04）
- 网卡：virtio + AF_PACKET TPACKET_v3
- 关闭 GRO/GSO 避免 segment 重组干扰
- 用 `taskset -c 2` 把 capture process 钉到一个 CPU

环境脚本：`benches/setup.sh`。

## 4. 工具栈

- `criterion`：库内部基准（reassembler / parser 微基准）
- `hyperfine --warmup 3`：CLI 启动时间（cold start）
- `/usr/bin/time -v`：RSS + CPU
- `tcpreplay`：注入预录 pcap
- `bcc-tools/profile`：CPU flamegraph
- `valgrind --tool=massif`：内存详细 profile
- `dropwatch`：内核丢包诊断

## 5. 复现脚本

`benches/run_all.sh`：

```sh
#!/usr/bin/env bash
set -euo pipefail
PCAP=${PCAP:-/data/caida-1g.pcap}
PATTERN='^GET '
mkdir -p out

# B1
hyperfine --warmup 1 --runs 5 \
    "ngrep -q -i '$PATTERN' -I $PCAP" \
    "./target/release/ngr '$PATTERN' --read $PCAP -o ndjson > /dev/null" \
    --export-json out/B1.json

# B2 ...
```

## 6. 出版形式

- `docs/benchmarks.md` 里嵌入 5-6 张图（throughput / RSS / dropped）
- README 第一屏放最有冲击力的那张
- 博客《How ngr is 5x faster than ngrep》详细解读

## 7. 反 cherry-pick 自律

- 不挑场景。所有 B1-B7 都跑，不管结果如何。
- 如果某个场景 ngr 输了，**写在 README 里**："In B6 with 100kpps, ngr currently sees X dropped where ngrep sees Y. Tracking issue #N."
- 公开 raw data（`out/*.json`）+ 复现脚本，让任何人能挑战。

## 8. 计划日程

- W17 周末：跑 B1-B7 第一遍，发现性能问题回头优化
- W18 周中：优化 → 再跑一遍 → 出图
- W18 周末：写 README + 博客 draft
- T-7 天：跑最终一遍，锁数据

## 9. 不做的事

- 不比拼 BPF 表达式 parse 速度（不重要的指标）
- 不和 tshark / Wireshark / Sniffnet 比（不同生态位）
- 不做"宇宙第一"营销。中性陈述事实更可信。
