# Light Config

A lightweight distributed configuration management center, inspired by Alibaba Diamond.

## Features

- **Lightweight**: Single-file SQLite storage, no need to deploy additional databases
- **Long Polling Push**: Real-time config change notification via HTTP long polling (like Diamond)
- **Cross-language**: Pure HTTP REST API, usable from any language
- **Simple & Easy**: Python/Go/Java/JS can all easily integrate

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                    Light Config Server                       │
│                     (Rust + SQLite)                         │
├─────────────────────────────────────────────────────────────┤
│  Config CRUD Module  │  Long Polling Module  │  SQLite DB   │
└─────────────────────────────────────────────────────────────┘
                              │
              ┌───────────────┼───────────────┐
              │   HTTP REST API              │
              │   POST /api/config           │
              │   GET  /api/config/item      │
              │   PUT  /api/config/item      │
              │   DEL  /api/config/item      │
              │   GET  /api/config/poll      │
              └───────────────┼───────────────┘
                              │
        ┌─────────────────────┼─────────────────────┐
        ▼                     ▼                     ▼
   Python SDK            Java SDK              Other SDKs
```

## Quick Start

### 1. Build and Run the Server

```bash
cd config-center
cargo build
cargo run
```

Server listens on `0.0.0.0:8080` by default.

### 2. HTTP API

#### Create Config
```bash
curl -X POST http://localhost:8080/api/config \
  -H "Content-Type: application/json" \
  -d '{"group_name": "app", "data_id": "settings", "content": "debug=true"}'
```

#### Get Config
```bash
curl "http://localhost:8080/api/config/item?group=app&data_id=settings"
```

#### Update Config
```bash
curl -X PUT "http://localhost:8080/api/config/item?group=app&data_id=settings" \
  -H "Content-Type: application/json" \
  -d '{"content": "debug=false"}'
```

#### Delete Config
```bash
curl -X DELETE "http://localhost:8080/api/config/item?group=app&data_id=settings"
```

#### Long Polling for Changes
```bash
curl "http://localhost:8080/api/config/poll?group=app&data_id=settings&version=1"
```

### 3. Python SDK

```bash
pip install requests
```

```python
import sys
sys.path.insert(0, 'python-sdk')
from config_center import ConfigClient

client = ConfigClient(
    server_url="http://localhost:8080",
    group="app",
    data_id="settings",
)

# Create config
client.create_config("debug=true")

# Get config
config = client.get_config()

# Update config
client.update_config("debug=false")

# Listen for changes
def on_change(new_content):
    print(f"Config changed: {new_content}")

client.on_change = on_change
client.start_watching()

import time
time.sleep(100)  # Keep running
```

### 4. Java SDK

```java
// Compile and run
javac -cp "lib/gson-2.10.1.jar" -d out src/main/java/com/configcenter/*.java
java -cp "out:lib/gson-2.10.1.jar" com.configcenter.ConfigCenterApplication
```

```java
ConfigClient client = new ConfigClient("http://localhost:8080", "app", "settings");

// Create config
client.createConfig("debug=true");

// Get config
JsonObject config = client.getConfig();

// Update config
client.updateConfig("debug=false");

// Listen for changes
client.setOnChange(newContent -> System.out.println("Config changed: " + newContent));
client.startWatching();
```

## API Reference

| Method | Path | Description |
|--------|------|-------------|
| POST | `/api/config` | Create a new config |
| GET | `/api/config/item?group=X&data_id=Y` | Get a config |
| PUT | `/api/config/item?group=X&data_id=Y` | Update a config |
| DELETE | `/api/config/item?group=X&data_id=Y` | Delete a config |
| GET | `/api/config/poll?group=X&data_id=Y&version=N` | Long polling for changes |
| GET | `/health` | Health check |

## Long Polling Principle

```
Client                                    Server
   |                                        |
   |-- GET /api/config/poll?version=N ----->|
   |                                        |
   |<--------- Hold connection 30s ----------|
   |                                        |
   |--- Config updated by another client ---|------+
   |                                        |       |
   |<---- Return latest config immediately -|       |
   |                                        |       |
   |---- Reconnect and wait again --------->|       |
   |                                        |       |
   +---- timeout or config change ----------+-------+
```

## Project Structure

```
light-config/
├── config-center/           # Rust server
│   ├── src/main.rs
│   ├── Cargo.toml
│   └── config.yaml
├── python-sdk/              # Python SDK
│   └── config_center/
│       └── __init__.py
├── java-sdk/               # Java SDK
│   ├── pom.xml
│   ├── lib/                 # Dependencies
│   └── src/main/java/com/configcenter/
│       ├── ConfigClient.java
│       └── ConfigCenterApplication.java
├── DEV_LOG.md              # Development log
└── README.md
```

## License

MIT