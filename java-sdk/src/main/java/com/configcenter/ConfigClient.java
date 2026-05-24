package com.configcenter;

import com.google.gson.Gson;
import com.google.gson.JsonObject;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.net.URLEncoder;
import java.util.Map;
import java.util.HashMap;
import java.util.function.Consumer;

/**
 * Config Center Java Client with long polling support
 * Uses Java built-in HttpURLConnection (no external dependencies)
 */
public class ConfigClient {
    private static final String JSON_MEDIA_TYPE = "application/json; charset=utf-8";
    private static final int CONNECT_TIMEOUT = 5000;
    private static final int READ_TIMEOUT = 35000;

    private final String serverUrl;
    private final String group;
    private final String dataId;
    private final Gson gson;

    private JsonObject localCache;
    private String localContent;
    private long version = 0;
    private volatile boolean watching = false;
    private Thread pollThread;

    private Consumer<String> onChange;

    public ConfigClient(String serverUrl, String group, String dataId) {
        this.serverUrl = serverUrl.endsWith("/") ? serverUrl.substring(0, serverUrl.length() - 1) : serverUrl;
        this.group = group;
        this.dataId = dataId;
        this.gson = new Gson();
    }

    private String getUrl(String path, Map<String, String> params) {
        StringBuilder sb = new StringBuilder(serverUrl).append(path);
        if (params != null && !params.isEmpty()) {
            sb.append("?");
            for (Map.Entry<String, String> entry : params.entrySet()) {
                try {
                    sb.append(entry.getKey()).append("=")
                      .append(URLEncoder.encode(entry.getValue(), "UTF-8"))
                      .append("&");
                } catch (Exception e) {
                    // ignore
                }
            }
            sb.deleteCharAt(sb.length() - 1);
        }
        return sb.toString();
    }

    private String getUrl(String path) {
        return getUrl(path, null);
    }

    private void log(String msg) {
        System.out.println("[ConfigClient] " + msg);
    }

    private JsonObject httpRequest(String urlStr, String method, String body) throws IOException {
        URL url = new URL(urlStr);
        HttpURLConnection conn = (HttpURLConnection) url.openConnection();
        conn.setRequestMethod(method);
        conn.setConnectTimeout(CONNECT_TIMEOUT);
        conn.setReadTimeout(READ_TIMEOUT);
        conn.setRequestProperty("Content-Type", JSON_MEDIA_TYPE);
        conn.setRequestProperty("Accept", JSON_MEDIA_TYPE);

        if (body != null && !body.isEmpty()) {
            conn.setDoOutput(true);
            try (OutputStream os = conn.getOutputStream()) {
                os.write(body.getBytes("UTF-8"));
            }
        }

        int responseCode = conn.getResponseCode();
        StringBuilder response = new StringBuilder();
        try (BufferedReader br = new BufferedReader(
                new InputStreamReader(
                    responseCode >= 400 ? conn.getErrorStream() : conn.getInputStream(), "UTF-8"))) {
            String line;
            while ((line = br.readLine()) != null) {
                response.append(line);
            }
        }

        JsonObject result = new JsonObject();
        result.addProperty("code", responseCode);
        result.addProperty("body", response.toString());
        return result;
    }

    /**
     * Create a new configuration
     */
    public JsonObject createConfig(String content) {
        JsonObject requestBody = new JsonObject();
        requestBody.addProperty("group_name", group);
        requestBody.addProperty("data_id", dataId);
        requestBody.addProperty("content", content);
        String bodyStr = requestBody.toString();

        try {
            JsonObject resp = httpRequest(getUrl("/api/config"), "POST", bodyStr);
            if (resp.get("code").getAsInt() == 201) {
                JsonObject config = gson.fromJson(resp.get("body").getAsString(), JsonObject.class);
                localCache = config;
                localContent = content;
                version = config.has("version") ? config.get("version").getAsLong() : 1;
                return config;
            }
        } catch (IOException e) {
            log("Failed to create config: " + e.getMessage());
        }
        return null;
    }

    /**
     * Get current configuration from server
     */
    public JsonObject getConfig() {
        Map<String, String> params = new HashMap<>();
        params.put("group", group);
        params.put("data_id", dataId);

        try {
            JsonObject resp = httpRequest(getUrl("/api/config/item", params), "GET", null);
            if (resp.get("code").getAsInt() == 200) {
                JsonObject config = gson.fromJson(resp.get("body").getAsString(), JsonObject.class);
                localCache = config;
                localContent = config.has("content") ? config.get("content").getAsString() : null;
                version = config.has("version") ? config.get("version").getAsLong() : 0;
                return config;
            }
        } catch (IOException e) {
            log("Failed to get config: " + e.getMessage());
        }
        return null;
    }

    /**
     * Update configuration
     */
    public JsonObject updateConfig(String content) {
        Map<String, String> params = new HashMap<>();
        params.put("group", group);
        params.put("data_id", dataId);

        JsonObject requestBody = new JsonObject();
        requestBody.addProperty("content", content);

        try {
            JsonObject resp = httpRequest(getUrl("/api/config/item", params), "PUT", requestBody.toString());
            if (resp.get("code").getAsInt() == 200) {
                JsonObject config = gson.fromJson(resp.get("body").getAsString(), JsonObject.class);
                localCache = config;
                localContent = content;
                version = config.has("version") ? config.get("version").getAsLong() : 0;
                return config;
            }
        } catch (IOException e) {
            log("Failed to update config: " + e.getMessage());
        }
        return null;
    }

    /**
     * Delete configuration
     */
    public boolean deleteConfig() {
        Map<String, String> params = new HashMap<>();
        params.put("group", group);
        params.put("data_id", dataId);

        try {
            JsonObject resp = httpRequest(getUrl("/api/config/item", params), "DELETE", null);
            return resp.get("code").getAsInt() == 204;
        } catch (IOException e) {
            log("Failed to delete config: " + e.getMessage());
        }
        return false;
    }

    /**
     * Long polling loop for config changes
     */
    private void pollLoop() {
        log("Poll loop started for " + group + "/" + dataId);
        while (watching) {
            try {
                Map<String, String> params = new HashMap<>();
                params.put("group", group);
                params.put("data_id", dataId);
                params.put("version", String.valueOf(version));

                JsonObject resp = httpRequest(getUrl("/api/config/poll", params), "GET", null);
                if (resp.get("code").getAsInt() == 200) {
                    String body = resp.get("body").getAsString();
                    JsonObject pollResponse = gson.fromJson(body, JsonObject.class);

                    boolean changed = pollResponse.has("changed") && pollResponse.get("changed").getAsBoolean();
                    if (changed && pollResponse.has("config")) {
                        JsonObject config = pollResponse.getAsJsonObject("config");
                        String newContent = config.has("content") ? config.get("content").getAsString() : null;
                        long newVersion = config.has("version") ? config.get("version").getAsLong() : 0;

                        if (newContent != null && !newContent.equals(localContent)) {
                            localContent = newContent;
                            version = newVersion;
                            localCache = config;

                            if (onChange != null) {
                                onChange.accept(newContent);
                            }
                        }
                    }
                }
            } catch (Exception e) {
                log("Poll error: " + e.getMessage());
            }

            // Small delay before next poll
            try {
                Thread.sleep(500);
            } catch (InterruptedException e) {
                break;
            }
        }
        log("Poll loop stopped for " + group + "/" + dataId);
    }

    /**
     * Start watching for config changes in background thread
     */
    public void startWatching() {
        if (pollThread != null && pollThread.isAlive()) {
            return;
        }
        watching = true;
        pollThread = new Thread(new Runnable() {
            @Override
            public void run() {
                pollLoop();
            }
        }, "config-poll-thread");
        pollThread.setDaemon(true);
        pollThread.start();
    }

    /**
     * Stop watching for config changes
     */
    public void stopWatching() {
        watching = false;
        if (pollThread != null) {
            pollThread.interrupt();
            try {
                pollThread.join(2000);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
        }
    }

    /**
     * Get current config content
     */
    public String getContent() {
        return localContent;
    }

    /**
     * Get current config version
     */
    public long getVersion() {
        return version;
    }

    /**
     * Set callback for config changes
     */
    public void setOnChange(Consumer<String> onChange) {
        this.onChange = onChange;
    }

    public String getGroup() {
        return group;
    }

    public String getDataId() {
        return dataId;
    }
}