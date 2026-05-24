# Config Center

轻量级分布式配置管理中心，灵感来自阿里 Diamond，使用 Rust + SQLite 实现。

## 特性

- **轻量级**: 单文件 SQLite 存储，无需额外部署数据库
- **长轮询推送**: 类似 Diamond 的 HTTP 长轮询机制，配置变更实时推送
- **跨语言**: 纯 HTTP API，所有语言均可使用
- **简单易用**: Python/Go/JS 均可轻松集成

## 快速开始

### 1. 启动服务器

```bash
cd config-center
cargo run
```

服务器默认监听 `0.0.0.0:8080`

### 2. HTTP API

#### 创建配置
```bash
curl -X POST http://localhost:8080/config \
  -H "Content-Type: application/json" \
  -d '{"group_name": "app", "data_id": "settings", "content": "debug=true"}'
```

#### 获取配置
```bash
curl http://localhost:8080/config/app/settings
```

#### 更新配置
```bash
curl -X PUT http://localhost:8080/config/app/settings \
  -H "Content-Type: application/json" \
  -d '{"content": "debug=false"}'
```

#### 删除配置
```bash
curl -X DELETE http://localhost:8080/config/app/settings
```

#### 长轮询等待变更
```bash
curl "http://localhost:8080/poll/app/settings?version=1"
```

### 3. Python SDK 使用

```bash
cd python-sdk
pip install -e .
```

```python
from config_center import ConfigClient

def on_change(new_content):
    print(f"配置变更: {new_content}")

client = ConfigClient(
    server_url="http://localhost:8080",
    group="app",
    data_id="settings",
    on_change=on_change,
)

# 获取配置
config = client.get_config()
print(config)

# 创建配置
client.create_config("hello = world")

# 更新配置
client.update_config("hello = rust")

# 启动监听变更
client.start_watching()

import time
time.sleep(100)  # 保持运行
```

## API 接口

| 方法 | 路径 | 说明 |
|------|------|------|
| GET | `/health` | 健康检查 |
| POST | `/config` | 创建配置 |
| GET | `/config/{group}/{data_id}` | 获取配置 |
| PUT | `/config/{group}/{data_id}` | 更新配置 |
| DELETE | `/config/{group}/{data_id}` | 删除配置 |
| GET | `/poll/{group}/{data_id}?version=N` | 长轮询等待变更 |

## 长轮询原理

```
客户端                           服务器
   |                               |
   |--- GET /poll/app/settings --->|  (带 version=N)
   |                               |
   |<-- 等待直到配置变化或超时30秒 --|  (HTTP 长连接)
   |                               |
   |--- 检测到 version > N --------|--------------+
   |                               |              |
   |<-- 返回最新配置 --------------|              |
   |                               |              |
```

## 项目结构

```
├── config-center/          # Rust 服务器
│   ├── src/main.rs
│   ├── Cargo.toml
│   └── config.yaml
├── python-sdk/             # Python SDK
│   └── config_center/
│       └── __init__.py
└── README.md
```

## License

MIT