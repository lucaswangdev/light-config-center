package com.configcenter;

import com.google.gson.JsonObject;

/**
 * Simple test application for Config Center Java SDK
 */
public class ConfigCenterApplication {

    public static void main(String[] args) throws Exception {
        System.out.println("=== Config Center Java SDK Test ===");

        String serverUrl = "http://localhost:8080";
        String group = "java_test";
        String dataId = "app_config";

        ConfigClient client = new ConfigClient(serverUrl, group, dataId);

        // 1. Create config
        System.out.println("\n=== 1. Create Config ===");
        JsonObject config = client.createConfig("initial_value");
        if (config != null) {
            System.out.println("Created: " + config);
        } else {
            System.out.println("Failed to create config");
        }

        // 2. Get config
        System.out.println("\n=== 2. Get Config ===");
        config = client.getConfig();
        if (config != null) {
            System.out.println("Got: " + config);
        }

        // 3. Update config
        System.out.println("\n=== 3. Update Config ===");
        config = client.updateConfig("updated_value_from_java");
        if (config != null) {
            System.out.println("Updated: " + config);
        }

        // 4. Verify content
        System.out.println("\n=== 4. Verify Content ===");
        System.out.println("Content: " + client.getContent());
        System.out.println("Version: " + client.getVersion());

        // 5. Delete config
        System.out.println("\n=== 5. Delete Config ===");
        boolean deleted = client.deleteConfig();
        System.out.println("Deleted: " + deleted);

        // 6. Long polling test
        System.out.println("\n=== 6. Long Polling Test ===");
        group = "longpoll_java_test";
        dataId = "config";
        ConfigClient pollClient = new ConfigClient(serverUrl, group, dataId);

        // Cleanup and create fresh config
        pollClient.deleteConfig();
        config = pollClient.createConfig("v1");
        System.out.println("Created config for polling: " + config);

        // Set up change listener
        pollClient.setOnChange(new java.util.function.Consumer<String>() {
            @Override
            public void accept(String newContent) {
                System.out.println("Config changed to: " + newContent);
            }
        });

        pollClient.startWatching();
        System.out.println("Started watching, will update in 10 seconds...");

        Thread.sleep(10000);

        // Simulate external update using another ConfigClient
        System.out.println("Simulating external update...");
        ConfigClient updater = new ConfigClient(serverUrl, group, dataId);
        updater.updateConfig("changed_by_java_poll_test!");

        Thread.sleep(3000);
        pollClient.stopWatching();

        System.out.println("\n=== Test Complete ===");
    }
}