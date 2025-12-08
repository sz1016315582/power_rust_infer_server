# power_rust_infer_server
2025/11/28版本：Rust 实现的 Power Adapter server（保持接口与北航python版本一致），未实装推理功能。 

2025/12/05版本：调整POST /picAnalyseRetNotify 为回调接口

### 功能概览
+ POST /picAnalyse
    - 接收电力侧请求，立即返回 {"code": 200}。推理完成后发起POST /picAnalyseRetNotify回调，返回分析结果。
+ GET /picAnalyseRetNotify
    - 返回服务内部缓存的所有结果：数组格式 [{"requestId": "...", "resultList": [...]}, ...]
+ POST /picAnalyseRetNotify
    - 请求体包含 {"requestId": "..."}，若缓存存在，返回该 requestId 的完整结果，否则返回 404。

### 配置与启动
#### 默认参数
+ --host (默认 0.0.0.0)
+ --port (默认 9100)
+ --type-mapping (默认 type_labels.yaml)
+ --label-font (默认 ../fonts/SimHei.ttf)

以下参数暂无实效

+ --model_path
+ --device
+ --image_size

#### 示例启动
```powershell
power_rust_infer_server \
> --host 0.0.0.0 \
> --port 9100
```

![](https://cdn.nlark.com/yuque/0/2025/png/58606528/1764331242636-c87a4f68-4489-4ba6-80fe-8348b2585487.png)

#### 测试
+ 使用仓库里的 `test_power_send.py` 提交请求（会直接 POST 到 /picAnalyse）：

```powershell
python test_power_send.py --url http://localhost:9100 images/01.jpg
```

![](https://cdn.nlark.com/yuque/0/2025/png/58606528/1764331222719-dcab95eb-1432-469e-a4ab-dcb54a4a9185.png)

+ 查询所有缓存结果：

```bash
curl http://localhost:9100/picAnalyseRetNotify
```

![](https://cdn.nlark.com/yuque/0/2025/png/58606528/1764331257064-283cb849-07c7-4834-a983-32e6dfa0e5c4.png)

+ 查询单个 requestId：

```bash
curl -X POST http://localhost:9100/picAnalyseRetNotify -H "Content-Type: application/json" -d '{"requestId":"req-..."}'
```

![](https://cdn.nlark.com/yuque/0/2025/png/58606528/1764331233520-56131e97-f7e6-4365-a197-183b024e3dc0.png)

