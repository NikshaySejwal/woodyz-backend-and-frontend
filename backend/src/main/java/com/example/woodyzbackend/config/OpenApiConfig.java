package com.example.woodyzbackend.config;

import java.util.Collections;
import java.util.Map;

import org.springdoc.core.customizers.OpenApiCustomiser;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.http.HttpMethod;

import io.swagger.v3.oas.models.Components;
import io.swagger.v3.oas.models.OpenAPI;
import io.swagger.v3.oas.models.Operation;
import io.swagger.v3.oas.models.PathItem;
import io.swagger.v3.oas.models.responses.ApiResponse;
import io.swagger.v3.oas.models.security.SecurityRequirement;
import io.swagger.v3.oas.models.security.SecurityScheme;

@Configuration
public class OpenApiConfig {
    private static final String BEARER_AUTH = "bearerAuth";

    @Bean
    public OpenApiCustomiser accessAndErrorContract() {
        return openApi -> {
            Components components = openApi.getComponents();
            if (components == null) {
                components = new Components();
                openApi.setComponents(components);
            }
            components.addSecuritySchemes(BEARER_AUTH, new SecurityScheme()
                    .type(SecurityScheme.Type.HTTP)
                    .scheme("bearer")
                    .bearerFormat("JWT"));

            if (openApi.getPaths() == null) return;
            for (Map.Entry<String, PathItem> entry : openApi.getPaths().entrySet()) {
                for (Map.Entry<PathItem.HttpMethod, Operation> method : entry.getValue().readOperationsMap().entrySet()) {
                    Operation operation = method.getValue();
                    String access = accessFor(method.getKey(), entry.getKey());
                    operation.addExtension("x-woodyz-access", access);
                    if ("public".equals(access)) {
                        operation.setSecurity(Collections.emptyList());
                    } else {
                        operation.addSecurityItem(new SecurityRequirement().addList(BEARER_AUTH));
                    }
                    if (operation.getResponses() != null && !operation.getResponses().containsKey("default")) {
                        operation.getResponses().addApiResponse("default", new ApiResponse()
                                .description("Error response; see API_ROUTE_INVENTORY.md for route-specific behavior."));
                    }
                }
            }
        };
    }

    private String accessFor(PathItem.HttpMethod method, String path) {
        String upperMethod = method.name();
        if (upperMethod.equals(HttpMethod.GET.name()) && path.equals("/api/users/profile")) {
            return "authenticated";
        }
        if ((upperMethod.equals(HttpMethod.POST.name()) &&
                (path.equals("/api/auth/login") || path.equals("/api/auth/signup") ||
                 path.equals("/api/support") || path.equals("/api/support/") ||
                 path.equals("/api/manufacturing/quotes") || path.equals("/api/payments/webhook"))) ||
                (upperMethod.equals(HttpMethod.GET.name()) &&
                 (path.startsWith("/uploads/") || path.startsWith("/api/reviews/product/") ||
                  path.equals("/api/products") || path.equals("/api/products/") ||
                  (path.startsWith("/api/products/") && !path.equals("/api/products/admin"))))) {
            return "public";
        }
        if (path.equals("/api/products/admin") || path.startsWith("/api/analytics/") ||
                path.startsWith("/api/coupons") || path.startsWith("/api/config") ||
                path.equals("/api/manufacturing/quotes/admin") ||
                (path.equals("/api/orders") && upperMethod.equals(HttpMethod.GET.name())) ||
                (path.equals("/api/support") && upperMethod.equals(HttpMethod.GET.name())) ||
                path.equals("/api/users/") ||
                (path.startsWith("/api/products/") && !path.equals("/api/products/admin") &&
                 !upperMethod.equals(HttpMethod.GET.name())) ||
                path.matches("/api/support/[^/]+/(status|message)") ||
                path.matches("/api/users/[^/]+(/blacklist)?") &&
                    (upperMethod.equals(HttpMethod.DELETE.name()) || path.endsWith("/blacklist"))) {
            return "admin";
        }
        if ((path.startsWith("/api/orders/") && upperMethod.equals(HttpMethod.GET.name())) ||
                (path.matches("/api/support/[^/]+") && upperMethod.equals(HttpMethod.GET.name())) ||
                (path.matches("/api/users/[^/]+") && upperMethod.equals(HttpMethod.GET.name()))) {
            return "owner_or_admin";
        }
        return "authenticated";
    }
}
