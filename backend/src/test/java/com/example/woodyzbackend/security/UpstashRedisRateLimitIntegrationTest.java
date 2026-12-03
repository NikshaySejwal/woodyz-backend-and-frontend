package com.example.woodyzbackend.security;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.HexFormat;
import java.util.UUID;

import javax.servlet.FilterChain;

import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.condition.EnabledIfEnvironmentVariable;
import org.springframework.boot.autoconfigure.AutoConfigurations;
import org.springframework.boot.autoconfigure.data.redis.RedisAutoConfiguration;
import org.springframework.boot.autoconfigure.data.redis.RedisProperties;
import org.springframework.boot.test.context.ConfigDataApplicationContextInitializer;
import org.springframework.boot.test.context.runner.ApplicationContextRunner;
import org.springframework.data.redis.connection.RedisConnection;
import org.springframework.data.redis.core.StringRedisTemplate;
import org.springframework.mock.web.MockHttpServletRequest;
import org.springframework.mock.web.MockHttpServletResponse;

class UpstashRedisRateLimitIntegrationTest {

    @Test
    void bindsRedisConnectionSettingsFromEnvironment() {
        redisContext().run(context -> {
            RedisProperties properties = context.getBean(RedisProperties.class);
            assertEquals(System.getenv().getOrDefault("SPRING_REDIS_HOST", "civil-chicken-238890.upstash.io"),
                    properties.getHost());
            assertEquals(Integer.parseInt(System.getenv().getOrDefault("SPRING_REDIS_PORT", "6379")),
                    properties.getPort());
            assertEquals(System.getenv().getOrDefault("SPRING_REDIS_USERNAME", "default"),
                    properties.getUsername());
            assertEquals(Boolean.parseBoolean(System.getenv().getOrDefault("SPRING_REDIS_SSL", "true")),
                    properties.isSsl());
            assertEquals(System.getenv().containsKey("SPRING_REDIS_PASSWORD"),
                    !properties.getPassword().isBlank());
        });
    }

    @Test
    @EnabledIfEnvironmentVariable(named = "SPRING_REDIS_PASSWORD", matches = ".+")
    void connectsToConfiguredRedisAndEnforcesLoginLimit() throws Exception {
        redisContext().run(context -> {
                    RedisProperties properties = context.getBean(RedisProperties.class);
                    assertTrue(properties.isSsl());

                    StringRedisTemplate redisTemplate = context.getBean(StringRedisTemplate.class);
                    try (RedisConnection connection = redisTemplate.getConnectionFactory().getConnection()) {
                        assertEquals("PONG", connection.ping());
                    }

                    String remoteAddress = "rate-limit-test-" + UUID.randomUUID();
                    String key = "security:rate:auth:" + hash("ip:" + remoteAddress);
                    redisTemplate.delete(key);
                    try {
                        RateLimitFilter filter = new RateLimitFilter(redisTemplate, true);
                        int[] forwardedRequests = {0};
                        FilterChain chain = (request, response) -> forwardedRequests[0]++;

                        for (int i = 0; i < 5; i++) {
                            MockHttpServletRequest request = new MockHttpServletRequest("POST", "/api/auth/login");
                            request.setRemoteAddr(remoteAddress);
                            MockHttpServletResponse response = new MockHttpServletResponse();
                            filter.doFilter(request, response, chain);
                            assertEquals(200, response.getStatus());
                        }

                        MockHttpServletRequest overLimitRequest =
                                new MockHttpServletRequest("POST", "/api/auth/login");
                        overLimitRequest.setRemoteAddr(remoteAddress);
                        MockHttpServletResponse overLimitResponse = new MockHttpServletResponse();
                        filter.doFilter(overLimitRequest, overLimitResponse, chain);

                        assertEquals(5, forwardedRequests[0]);
                        assertEquals(429, overLimitResponse.getStatus());
                    } finally {
                        redisTemplate.delete(key);
                    }
                });
    }

    private static ApplicationContextRunner redisContext() {
        return new ApplicationContextRunner()
                .withInitializer(new ConfigDataApplicationContextInitializer())
                .withConfiguration(AutoConfigurations.of(RedisAutoConfiguration.class));
    }

    private static String hash(String value) throws Exception {
        return HexFormat.of().formatHex(
                MessageDigest.getInstance("SHA-256").digest(value.getBytes(StandardCharsets.UTF_8)));
    }
}
