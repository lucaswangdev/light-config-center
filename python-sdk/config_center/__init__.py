"""
Config Center Python SDK
A lightweight distributed configuration management client
"""

import threading
import time
import hashlib
import json
from typing import Optional, Callable, Dict, Any
import requests


class ConfigClient:
    """Configuration center client with long polling support"""

    def __init__(
        self,
        server_url: str = "http://localhost:8080",
        group: str = "default",
        data_id: str = "config",
        on_change: Optional[Callable[[str], None]] = None,
    ):
        """
        Args:
            server_url: Config center server URL
            group: Config group name
            data_id: Config data ID
            on_change: Callback when config changes
        """
        self.server_url = server_url.rstrip("/")
        self.group = group
        self.data_id = data_id
        self.on_change = on_change

        self._local_cache: Optional[Dict[str, Any]] = None
        self._local_content: Optional[str] = None
        self._version: int = 0
        self._poll_thread: Optional[threading.Thread] = None
        self._stop_poll = threading.Event()

    def _compute_md5(self, content: str) -> str:
        return hashlib.md5(content.encode()).hexdigest()

    def _get_url(self, path: str) -> str:
        return f"{self.server_url}{path}"

    def get_config(self) -> Optional[Dict[str, Any]]:
        """Get current configuration from server"""
        try:
            resp = requests.get(
                self._get_url("/api/config/item"),
                params={"group": self.group, "data_id": self.data_id},
                timeout=5,
            )
            if resp.status_code == 200:
                data = resp.json()
                self._local_cache = data
                self._local_content = data.get("content")
                self._version = data.get("version", 0)
                return data
            return None
        except Exception as e:
            print(f"Failed to get config: {e}")
            return None

    def create_config(self, content: str) -> Optional[Dict[str, Any]]:
        """Create a new configuration"""
        try:
            resp = requests.post(
                self._get_url("/api/config"),
                json={
                    "group_name": self.group,
                    "data_id": self.data_id,
                    "content": content,
                },
                timeout=5,
            )
            if resp.status_code == 201:
                data = resp.json()
                self._local_cache = data
                self._local_content = content
                self._version = data.get("version", 1)
                return data
            return None
        except Exception as e:
            print(f"Failed to create config: {e}")
            return None

    def update_config(self, content: str) -> Optional[Dict[str, Any]]:
        """Update configuration"""
        try:
            resp = requests.put(
                self._get_url("/api/config/item"),
                params={"group": self.group, "data_id": self.data_id},
                json={"content": content},
                timeout=5,
            )
            if resp.status_code == 200:
                data = resp.json()
                self._local_cache = data
                self._local_content = content
                self._version = data.get("version", 0)
                return data
            return None
        except Exception as e:
            print(f"Failed to update config: {e}")
            return None

    def delete_config(self) -> bool:
        """Delete configuration"""
        try:
            resp = requests.delete(
                self._get_url("/api/config/item"),
                params={"group": self.group, "data_id": self.data_id},
                timeout=5,
            )
            return resp.status_code == 204
        except Exception as e:
            print(f"Failed to delete config: {e}")
            return False

    def _poll_loop(self):
        """Long polling loop"""
        while not self._stop_poll.is_set():
            try:
                resp = requests.get(
                    self._get_url("/api/config/poll"),
                    params={"group": self.group, "data_id": self.data_id, "version": self._version},
                    timeout=35,
                )
                if resp.status_code == 200:
                    data = resp.json()
                    if data.get("changed") and data.get("config"):
                        config = data["config"]
                        new_content = config.get("content")
                        new_version = config.get("version", 0)

                        # Check if content actually changed
                        if new_content != self._local_content:
                            self._local_content = new_content
                            self._version = new_version
                            self._local_cache = config

                            if self.on_change:
                                self.on_change(new_content)
            except Exception as e:
                print(f"Poll error: {e}")

            # Small delay before next poll
            time.sleep(0.5)

    def start_watching(self):
        """Start watching for config changes in background thread"""
        if self._poll_thread is None or not self._poll_thread.is_alive():
            self._stop_poll.clear()
            self._poll_thread = threading.Thread(target=self._poll_loop, daemon=True)
            self._poll_thread.start()

    def stop_watching(self):
        """Stop watching for config changes"""
        self._stop_poll.set()
        if self._poll_thread:
            self._poll_thread.join(timeout=2)

    def get_content(self) -> Optional[str]:
        """Get current config content"""
        return self._local_content

    def get_version(self) -> int:
        """Get current config version"""
        return self._version


if __name__ == "__main__":
    # Example usage
    client = ConfigClient(
        server_url="http://localhost:8080",
        group="app",
        data_id="settings",
    )

    def on_config_change(new_content):
        print(f"Config changed to: {new_content}")

    client.on_change = on_config_change

    # Try to get existing config, or create one
    config = client.get_config()
    if not config:
        print("Creating new config...")
        client.create_config("hello = world")

    # Start watching for changes
    print("Start watching for changes...")
    client.start_watching()

    # Keep main thread alive
    try:
        while True:
            time.sleep(1)
    except KeyboardInterrupt:
        client.stop_watching()
        print("Stopped")