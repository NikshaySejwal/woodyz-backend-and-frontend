package com.example.woodyzbackend.config;

import com.sendgrid.Client;
import com.sendgrid.SendGrid;
import org.apache.http.client.config.RequestConfig;
import org.apache.http.impl.client.CloseableHttpClient;
import org.apache.http.impl.client.HttpClients;
import org.springframework.beans.factory.annotation.Value;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;

/**
 * Configuration class for SendGrid email integration.
 * This class initializes the SendGrid client using an API key provided via environment variables.
 * 
 * Connections:
 * - Used by `EmailService` to send transactional emails (e.g., order confirmations).
 * - Relies on the `sendgrid.api.key` property in `application.properties`.
 */
@Configuration
public class SendGridConfig {

    @Value("${sendgrid.api.key:}")
    private String apiKey;

    /**
     * Creates and provides a `SendGrid` bean for use across the application.
     * 
     * @return A configured `SendGrid` client with explicit HTTP timeouts.
     */
    @Bean
    public SendGrid sendGrid() {
        RequestConfig requestConfig = RequestConfig.custom()
                .setConnectTimeout(10_000)
                .setConnectionRequestTimeout(10_000)
                .setSocketTimeout(30_000)
                .build();
        CloseableHttpClient httpClient = HttpClients.custom()
                .setDefaultRequestConfig(requestConfig)
                .build();
        return new SendGrid(apiKey, new Client(httpClient));
    }
}
