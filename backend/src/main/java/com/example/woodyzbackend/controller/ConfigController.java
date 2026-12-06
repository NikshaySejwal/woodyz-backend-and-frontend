package com.example.woodyzbackend.controller;

import java.util.Map;

import javax.sql.DataSource;

import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;

/**
 * Exposes a safe database health indicator to administrators.
 */
@RestController
@RequestMapping("/api/config")
public class ConfigController {

    private static final Logger LOGGER = LoggerFactory.getLogger(ConfigController.class);
    private final DataSource dataSource;

    public ConfigController(DataSource dataSource) {
        this.dataSource = dataSource;
    }

    @GetMapping
    public Map<String, String> getConfig() {
        try (java.sql.Connection connection = dataSource.getConnection()) {
            return Map.of("databaseStatus", connection.isValid(2) ? "DB: Connected" : "DB: Unavailable");
        } catch (java.sql.SQLException exception) {
            LOGGER.error("Database health check failed", exception);
            return Map.of("databaseStatus", "DB: Unavailable");
        }
    }
}
