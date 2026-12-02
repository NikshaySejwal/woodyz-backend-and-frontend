package com.example.woodyzbackend.security;

import java.io.IOException;

import javax.servlet.FilterChain;
import javax.servlet.ServletException;
import javax.servlet.http.HttpServletRequest;
import javax.servlet.http.HttpServletResponse;

import org.springframework.beans.factory.annotation.Value;
import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.security.authentication.UsernamePasswordAuthenticationToken;
import org.springframework.security.core.context.SecurityContextHolder;
import org.springframework.security.core.userdetails.UserDetails;
import org.springframework.security.core.userdetails.UserDetailsService;
import org.springframework.security.web.authentication.WebAuthenticationDetailsSource;
import org.springframework.stereotype.Service;
import org.springframework.transaction.PlatformTransactionManager;
import org.springframework.transaction.support.TransactionTemplate;

import com.example.woodyzbackend.entity.User;
import com.example.woodyzbackend.repository.UserRepository;

@Service
public class PostgresRlsContext {

    private final JdbcTemplate jdbcTemplate;
    private final UserRepository userRepository;
    private final TransactionTemplate transactionTemplate;
    private final boolean enabled;

    public PostgresRlsContext(JdbcTemplate jdbcTemplate, UserRepository userRepository,
            PlatformTransactionManager transactionManager,
            @Value("${app.rls.enabled:false}") boolean enabled) {
        this.jdbcTemplate = jdbcTemplate;
        this.userRepository = userRepository;
        this.transactionTemplate = new TransactionTemplate(transactionManager);
        this.enabled = enabled;
    }

    public boolean isEnabled() {
        return enabled;
    }

    public void executeAsAdmin(Runnable action) {
        if (!enabled) {
            action.run();
            return;
        }
        transactionTemplate.executeWithoutResult(status -> {
            setContext("app.username", "");
            setContext("app.user_id", "");
            setContext("app.is_admin", "true");
            setContext("app.auth_lookup", "false");
            setContext("app.retention_job", "false");
            action.run();
        });
    }

    public void filter(String username, HttpServletRequest request, HttpServletResponse response,
            FilterChain chain, UserDetailsService userDetailsService) throws IOException, ServletException {
        try {
            transactionTemplate.executeWithoutResult(status -> {
                try {
                    boolean authLookup = username == null && "POST".equalsIgnoreCase(request.getMethod())
                            && ("/api/auth/login".equals(request.getRequestURI())
                                    || "/api/auth/signup".equals(request.getRequestURI()));
                    setContext("app.username", username == null ? "" : username);
                    setContext("app.user_id", "");
                    setContext("app.is_admin", "false");
                    setStaffPermissions(null);
                    setContext("app.auth_lookup", Boolean.toString(authLookup));
                    setContext("app.retention_job", "false");

                    if (username != null) {
                        UserDetails details = userDetailsService.loadUserByUsername(username);
                        User user = userRepository.findByUsername(username);
                        if (user == null) {
                            throw new IllegalStateException("Authenticated account could not be resolved");
                        }
                        if (details.isEnabled()) {
                            java.util.Set<String> authorities = details.getAuthorities().stream()
                                    .map(org.springframework.security.core.GrantedAuthority::getAuthority)
                                    .collect(java.util.stream.Collectors.toSet());
                            boolean admin = authorities.contains("ROLE_ADMIN") || authorities.contains("ROLE_SUPER_ADMIN");
                            setContext("app.user_id", user.getId().toString());
                            setContext("app.is_admin", Boolean.toString(admin));
                            setStaffPermissions(authorities);
                            UsernamePasswordAuthenticationToken authentication = new UsernamePasswordAuthenticationToken(
                                    details, null, details.getAuthorities());
                            authentication.setDetails(new WebAuthenticationDetailsSource().buildDetails(request));
                            SecurityContextHolder.getContext().setAuthentication(authentication);
                        }
                    }
                    chain.doFilter(request, response);
                } catch (IOException | ServletException exception) {
                    status.setRollbackOnly();
                    throw new FilterExecutionException(exception);
                }
            });
        } catch (FilterExecutionException exception) {
            if (exception.getCause() instanceof IOException) {
                throw (IOException) exception.getCause();
            }
            throw (ServletException) exception.getCause();
        }
    }

    private void setStaffPermissions(java.util.Set<String> authorities) {
        java.util.Set<String> roles = authorities == null ? java.util.Collections.emptySet() : authorities;
        boolean admin = roles.contains("ROLE_ADMIN") || roles.contains("ROLE_SUPER_ADMIN");
        boolean orderRead = admin || roles.contains("ROLE_SALES") || roles.contains("ROLE_READ_ONLY");
        boolean staff = admin || roles.stream().anyMatch(role -> java.util.Set.of("ROLE_SALES",
                "ROLE_MANUFACTURING", "ROLE_FINANCE", "ROLE_INVENTORY", "ROLE_READ_ONLY").contains(role));
        boolean quoteRead = admin || roles.stream().anyMatch(role -> java.util.Set.of("ROLE_SALES",
                "ROLE_MANUFACTURING", "ROLE_READ_ONLY").contains(role));
        boolean quoteWrite = admin || roles.stream().anyMatch(role -> java.util.Set.of("ROLE_SALES",
                "ROLE_MANUFACTURING").contains(role));
        boolean estimateRead = quoteRead || roles.contains("ROLE_FINANCE");
        boolean estimateWrite = admin || roles.contains("ROLE_MANUFACTURING") || roles.contains("ROLE_FINANCE");
        boolean contentWrite = admin || roles.contains("ROLE_MANUFACTURING");
        boolean jobRead = admin || roles.stream().anyMatch(role -> java.util.Set.of("ROLE_MANUFACTURING",
                "ROLE_INVENTORY", "ROLE_READ_ONLY").contains(role));
        boolean jobWrite = admin || roles.stream().anyMatch(role -> java.util.Set.of("ROLE_MANUFACTURING",
                "ROLE_INVENTORY").contains(role));
        boolean invoiceRead = admin || roles.stream().anyMatch(role -> java.util.Set.of("ROLE_FINANCE",
                "ROLE_READ_ONLY").contains(role));
        boolean invoiceWrite = admin || roles.contains("ROLE_FINANCE");
        boolean inventoryRead = admin || roles.contains("ROLE_INVENTORY") || roles.contains("ROLE_READ_ONLY");
        boolean inventoryWrite = admin || roles.contains("ROLE_INVENTORY");
        boolean purchaseRead = inventoryRead;
        boolean purchaseWrite = inventoryWrite;
        boolean partyRead = admin || roles.stream().anyMatch(role -> java.util.Set.of("ROLE_SALES",
                "ROLE_FINANCE", "ROLE_INVENTORY", "ROLE_READ_ONLY").contains(role));
        boolean partyWrite = admin || roles.stream().anyMatch(role -> java.util.Set.of("ROLE_SALES",
                "ROLE_FINANCE", "ROLE_INVENTORY").contains(role));

        setContext("app.is_staff", Boolean.toString(staff));
        setContext("app.can_quote_read", Boolean.toString(quoteRead));
        setContext("app.can_quote_write", Boolean.toString(quoteWrite));
        setContext("app.can_order_read", Boolean.toString(orderRead));
        setContext("app.can_estimate_read", Boolean.toString(estimateRead));
        setContext("app.can_estimate_write", Boolean.toString(estimateWrite));
        setContext("app.can_content_write", Boolean.toString(contentWrite));
        setContext("app.can_job_read", Boolean.toString(jobRead));
        setContext("app.can_job_write", Boolean.toString(jobWrite));
        setContext("app.can_invoice_read", Boolean.toString(invoiceRead));
        setContext("app.can_invoice_write", Boolean.toString(invoiceWrite));
        setContext("app.can_inventory_read", Boolean.toString(inventoryRead));
        setContext("app.can_inventory_write", Boolean.toString(inventoryWrite));
        setContext("app.can_purchase_read", Boolean.toString(purchaseRead));
        setContext("app.can_purchase_write", Boolean.toString(purchaseWrite));
        setContext("app.can_party_read", Boolean.toString(partyRead));
        setContext("app.can_party_write", Boolean.toString(partyWrite));
    }

    private static final java.util.logging.Logger LOG = java.util.logging.Logger.getLogger(PostgresRlsContext.class.getName());

    private void setContext(String name, String value) {
        try {
            jdbcTemplate.queryForObject("SELECT set_config(?, ?, true)", String.class, name, value);
        } catch (Exception e) {
            LOG.warning("Failed to set RLS context " + name + "=" + value + ": " + e.getMessage());
        }
    }

    private static final class FilterExecutionException extends RuntimeException {
        private static final long serialVersionUID = 1L;

        private FilterExecutionException(Exception cause) {
            super(cause);
        }
    }
}
