package com.example.woodyzbackend.security;

import java.io.IOException;
import java.util.Arrays;

import javax.servlet.FilterChain;
import javax.servlet.ServletException;
import javax.servlet.http.HttpServletRequest;
import javax.servlet.http.HttpServletResponse;

import org.springframework.lang.NonNull;
import org.springframework.security.core.Authentication;
import org.springframework.security.core.context.SecurityContextHolder;
import org.springframework.web.filter.OncePerRequestFilter;

import com.example.woodyzbackend.service.AdminAuditService;

public class AdminAuditFilter extends OncePerRequestFilter {

    private final AdminAuditService auditService;

    public AdminAuditFilter(AdminAuditService auditService) {
        this.auditService = auditService;
    }

    @Override
    protected void doFilterInternal(@NonNull HttpServletRequest request, @NonNull HttpServletResponse response,
            @NonNull FilterChain filterChain) throws ServletException, IOException {
        Authentication authentication = SecurityContextHolder.getContext().getAuthentication();
        String requestUri = request.getRequestURI();
        if (!isAuditActor(authentication) || !requestUri.startsWith("/api/")
                || !isLegacyAdmin(authentication) && !requestUri.startsWith("/api/admin/")) {
            filterChain.doFilter(request, response);
            return;
        }

        try {
            filterChain.doFilter(request, response);
        } finally {
            String[] pathSegments = request.getRequestURI().split("/");
            int resourceSegment = pathSegments.length > 2 && "admin".equals(pathSegments[2]) ? 3 : 2;
            String resourceType = pathSegments.length > resourceSegment
                    && pathSegments[resourceSegment].matches("[A-Za-z0-9_-]{1,80}")
                            ? pathSegments[resourceSegment]
                            : "other";
            Long resourceId = Arrays.stream(pathSegments)
                    .skip(3)
                    .filter(segment -> segment.matches("[0-9]{1,18}"))
                    .map(Long::valueOf)
                    .findFirst()
                    .orElse(null);
            auditService.record(authentication.getName(),
                    request.getMethod() + " /api/" + resourceType,
                    resourceType, resourceId, response.getStatus());
        }
    }

    private boolean isAuditActor(Authentication authentication) {
        return authentication != null && authentication.isAuthenticated()
                && authentication.getAuthorities().stream()
                        .anyMatch(authority -> Arrays.asList("ROLE_ADMIN", "ROLE_SUPER_ADMIN", "ROLE_MANUFACTURING",
                                "ROLE_FINANCE", "ROLE_INVENTORY", "ROLE_SALES", "ROLE_READ_ONLY")
                                .contains(authority.getAuthority()));
    }

    private boolean isLegacyAdmin(Authentication authentication) {
        return authentication.getAuthorities().stream()
                .anyMatch(authority -> "ROLE_ADMIN".equals(authority.getAuthority())
                        || "ROLE_SUPER_ADMIN".equals(authority.getAuthority()));
    }
}
