# power_rust_infer_server (MVP)

Rust 实现的 Power Adapter MVP（保留接口、后台转发调度并缓存结果）。

功能概览
- POST /picAnalyse
  - 接收电力侧请求（兼容原 Python `power_adapter` 的请求体字段），立即返回 {"code": 200}。
  - 后台将请求转发到 `scheduler`（配置项 `--scheduler-url`），并把 scheduler 的完整响应以 `requestId` 为键缓存。
- GET /picAnalyseRetNotify
  - 返回服务内部缓存的所有结果：数组格式 [{"requestId": "...", "result": {...}}, ...]
- POST /picAnalyseRetNotify
  - 请求体包含 {"requestId": "..."}，若缓存存在，返回该 requestId 的完整结果，否则返回 404。

配置与启动

默认参数（可通过 CLI 覆盖）
- --host (默认 0.0.0.0)
- --port (默认 9100)
- --scheduler-url (默认 http://localhost:8090)
- --scheduler-timeout (秒，默认 60)
- --type-mapping (默认 type_labels.yaml)
- --label-font (默认 ../fonts/SimHei.ttf)

示例启动（PowerShell）
```powershell
cd 绝对路径\power_rust_infer_server
cargo run -- --port 9100 --scheduler-url http://localhost:8090 --scheduler-timeout 60
```

测试
- 使用仓库里的 `test_power_send.py` 提交请求（会直接 POST 到 /picAnalyse）：
```powershell
python ..\test_power_send.py --url http://localhost:9100 images/01.jpg
```
- 查询所有缓存结果：
```bash
curl http://localhost:9100/picAnalyseRetNotify
```
- 查询单个 requestId：
```bash
curl -X POST http://localhost:9100/picAnalyseRetNotify -H "Content-Type: application/json" -d '{"requestId":"req-..."}'
```

实现说明与假设
- 后台转发：服务会把接收到的请求 JSON POST 到 `scheduler_url` + `/picAnalyse`（如果 `scheduler_url` 本身包含路径会仍追加 `/picAnalyse`）。这是一个简单的、兼容现有调度器的方案；如需其它路径请在启动时传入具体 `--scheduler-url`（例如 `http://host:port/your_path`）。
- 缓存实现：使用进程内的 HashMap (Arc<RwLock<HashMap<String, serde_json::Value>>>)，适合本地测试与开发；生产请替换为 Redis 或持久化存储。
- type-mapping 与 label-font：当前仅在启动时尝试加载 type-mapping（如存在则解析），label-font 参数仅保存但未在处理流中使用（为后续绘制/后处理预留）。

```text
代码结构：
- src/main.rs  主程序（路由、后台转发、缓存）
- Cargo.toml   依赖
```

## 合规短期说明

- 默认开发端口为 `9100`，演示/测试用；若需满足需求方附录 N 的端口规范（如 20011/20012/20013/20014），可在部署时把 `--port` 指定为相应端口，或要求我实现多端口监听。
- 已实现的合规要点：
  - 交互使用 HTTP + JSON
  - `POST /picAnalyse` 先应答（立即返回 `{"code":200}`），后台异步生成结果并主动回调（先尝试 `callbackUrl/notifyUrl`，否则基于 `requestHostIp:requestHostPort` 构造回调地址）。
  - 回调结果会写入内存缓存并带上 `notify_status` 字段以反映回调是否成功。
- 安全与限制（短期实现）：只允许回调到本机或内网地址（`localhost`, `127.0.0.1`, `10.x.x.x`, `172.16.x.x - 172.31.x.x`, `192.168.x.x`）。如需对外网回调，请明确白名单或调整代码中的白名单逻辑。
- 新增 CLI 参数：`--model_path`（占位），用于后续模型文件路径配置。
