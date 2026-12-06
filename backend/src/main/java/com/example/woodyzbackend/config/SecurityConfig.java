package com.example.woodyzbackend.config;

import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.security.authentication.AuthenticationManager;
import org.springframework.security.config.annotation.authentication.configuration.AuthenticationConfiguration;
import org.springframework.security.config.annotation.method.configuration.EnableGlobalMethodSecurity;
import org.springframework.security.config.annotation.web.builders.HttpSecurity;
import org.springframework.security.config.annotation.web.configuration.EnableWebSecurity;
import org.springframework.security.config.http.SessionCreationPolicy;
import org.springframework.security.crypto.bcrypt.BCryptPasswordEncoder;
import org.springframework.security.crypto.password.PasswordEncoder;
import org.springframework.security.web.SecurityFilterChain;
import org.springframework.security.web.authentication.UsernamePasswordAuthenticationFilter;
import org.springframework.beans.factory.annotation.Value;
import org.springframework.beans.factory.annotation.Autowired;
import com.example.woodyzbackend.security.CustomAuthEntryPoint;
import org.springframework.boot.web.servlet.FilterRegistrationBean;
import org.springframework.http.HttpMethod;
import org.springframework.web.cors.CorsConfigurationSource;
import org.springframework.web.cors.UrlBasedCorsConfigurationSource;
import org.springframework.web.cors.CorsConfiguration;

import com.example.woodyzbackend.security.JwtAuthenticationFilter;
import com.example.woodyzbackend.security.AdminAuditFilter;
import com.example.woodyzbackend.security.RateLimitFilter;
import com.example.woodyzbackend.security.RequestLoggingFilter;

@Configuration
@EnableWebSecurity
@EnableGlobalMethodSecurity(prePostEnabled = true)
public class SecurityConfig {

    @Autowired
    private CustomAuthEntryPoint customAuthEntryPoint;

    @Bean
    public JwtAuthenticationFilter jwtAuthenticationFilter() {
        return new JwtAuthenticationFilter();
    }

    @Bean
    public RequestLoggingFilter requestLoggingFilter() {
        return new RequestLoggingFilter();
    }

    @Bean
    public PasswordEncoder passwordEncoder() {
        return new BCryptPasswordEncoder();
    }

    @Bean
    public AuthenticationManager authenticationManager(AuthenticationConfiguration authenticationConfiguration)
            throws Exception {
        return authenticationConfiguration.getAuthenticationManager();
    }

    @Bean
    public SecurityFilterChain filterChain(HttpSecurity http,
            @Value("${app.security.require-https:true}") boolean requireHttps,
            RateLimitFilter rateLimitFilter, AdminAuditFilter adminAuditFilter) throws Exception {
        http.cors().and().csrf().disable()
                .sessionManagement().sessionCreationPolicy(SessionCreationPolicy.STATELESS).and()
                .headers(headers -> headers
                .httpStrictTransportSecurity(hsts -> hsts
                .includeSubDomains(true)
                .preload(true)
                .maxAgeInSeconds(31536000))
                .frameOptions(frameOptions -> frameOptions.deny())
                .contentTypeOptions()
                .and()
                .addHeaderWriter(new org.springframework.security.web.header.writers.StaticHeadersWriter(
                        "Permissions-Policy", "camera=(), microphone=(), geolocation=()"))
                .referrerPolicy(referrer -> referrer.policy(
                        org.springframework.security.web.header.writers.ReferrerPolicyHeaderWriter.ReferrerPolicy.NO_REFERRER))
                .contentSecurityPolicy(csp -> csp.policyDirectives(
                        "default-src 'none'; frame-ancestors 'none'; base-uri 'none'"))
                )
                .authorizeRequests()
                .antMatchers("/actuator/health").permitAll()
                .antMatchers("/actuator/**").hasAnyRole("ADMIN", "SUPER_ADMIN")
                .antMatchers("/privacy-policy", "/terms-and-conditions").permitAll()
                .antMatchers("/api/auth/**").permitAll()
                .antMatchers(org.springframework.http.HttpMethod.GET, "/api/public/manufacturing-content").permitAll()
                .antMatchers(HttpMethod.GET, "/api/public/manufacturing-catalog").permitAll()
                .antMatchers(HttpMethod.GET, "/api/admin/inventory/**")
                .hasAnyRole("ADMIN", "SUPER_ADMIN", "INVENTORY", "READ_ONLY")
                .antMatchers(HttpMethod.POST, "/api/admin/inventory/**")
                .hasAnyRole("ADMIN", "SUPER_ADMIN", "INVENTORY")
                .antMatchers(HttpMethod.PUT, "/api/admin/inventory/**")
                .hasAnyRole("ADMIN", "SUPER_ADMIN", "INVENTORY")
                .antMatchers(HttpMethod.GET, "/api/admin/purchase-orders/**")
                .hasAnyRole("ADMIN", "SUPER_ADMIN", "INVENTORY", "READ_ONLY")
                .antMatchers(HttpMethod.POST, "/api/admin/purchase-orders/**")
                .hasAnyRole("ADMIN", "SUPER_ADMIN", "INVENTORY")
                .antMatchers(HttpMethod.PUT, "/api/admin/purchase-orders/**")
                .hasAnyRole("ADMIN", "SUPER_ADMIN", "INVENTORY")
                .antMatchers(HttpMethod.GET, "/api/admin/parties/**")
                .hasAnyRole("ADMIN", "SUPER_ADMIN", "SALES", "FINANCE", "INVENTORY", "READ_ONLY")
                .antMatchers(HttpMethod.POST, "/api/admin/parties/**")
                .hasAnyRole("ADMIN", "SUPER_ADMIN", "SALES", "FINANCE", "INVENTORY")
                .antMatchers(HttpMethod.PUT, "/api/admin/parties/**")
                .hasAnyRole("ADMIN", "SUPER_ADMIN", "SALES", "FINANCE", "INVENTORY")
                .antMatchers(HttpMethod.DELETE, "/api/admin/parties/**")
                .hasAnyRole("ADMIN", "SUPER_ADMIN", "SALES", "FINANCE", "INVENTORY")
                .antMatchers(HttpMethod.GET, "/api/admin/billing/**")
                .hasAnyRole("ADMIN", "SUPER_ADMIN", "FINANCE", "READ_ONLY")
                .antMatchers(HttpMethod.POST, "/api/admin/billing/**")
                .hasAnyRole("ADMIN", "SUPER_ADMIN", "FINANCE")
                .antMatchers(HttpMethod.PUT, "/api/admin/billing/**")
                .hasAnyRole("ADMIN", "SUPER_ADMIN", "FINANCE")
                .antMatchers("/api/admin/**").authenticated()
                .antMatchers(org.springframework.http.HttpMethod.GET, "/api/user/profile", "/api/users/profile").authenticated()
                .antMatchers(org.springframework.http.HttpMethod.GET, "/api/products/admin").hasAnyRole("ADMIN", "SUPER_ADMIN")
                .antMatchers(org.springframework.http.HttpMethod.GET, "/api/products/**").permitAll()
                .antMatchers(org.springframework.http.HttpMethod.GET, "/uploads/**").permitAll()
                .antMatchers(org.springframework.http.HttpMethod.GET, "/api/reviews/product/**").permitAll()
                .antMatchers(org.springframework.http.HttpMethod.POST, "/api/reviews/**").authenticated()
                .antMatchers(org.springframework.http.HttpMethod.GET, "/api/reviews/user").authenticated()
                .antMatchers(org.springframework.http.HttpMethod.POST, "/api/support", "/api/support/").permitAll()
                .antMatchers(org.springframework.http.HttpMethod.POST, "/api/manufacturing/quotes").permitAll()
                .antMatchers(org.springframework.http.HttpMethod.GET, "/api/manufacturing/quotes/admin").hasAnyRole("ADMIN", "SUPER_ADMIN")
                .antMatchers(org.springframework.http.HttpMethod.GET, "/api/support/user").authenticated()
                .antMatchers(org.springframework.http.HttpMethod.GET, "/api/support", "/api/support/").hasAnyRole("ADMIN", "SUPER_ADMIN")
                .antMatchers(org.springframework.http.HttpMethod.GET, "/api/support/{id}").authenticated()
                .antMatchers(org.springframework.http.HttpMethod.PUT, "/api/support/**").hasAnyRole("ADMIN", "SUPER_ADMIN")
                .antMatchers(org.springframework.http.HttpMethod.POST, "/api/support/*/message").hasAnyRole("ADMIN", "SUPER_ADMIN")
                .antMatchers(org.springframework.http.HttpMethod.POST, "/api/products/**").hasAnyRole("ADMIN", "SUPER_ADMIN")
                .antMatchers(org.springframework.http.HttpMethod.PUT, "/api/products/**").hasAnyRole("ADMIN", "SUPER_ADMIN")
                .antMatchers(org.springframework.http.HttpMethod.DELETE, "/api/products/**").hasAnyRole("ADMIN", "SUPER_ADMIN")
                .antMatchers("/api/analytics/**").hasAnyRole("ADMIN", "SUPER_ADMIN")
                .antMatchers(HttpMethod.POST, "/api/coupons/validate").permitAll()
                .antMatchers("/api/coupons/**").hasAnyRole("ADMIN", "SUPER_ADMIN")
                .antMatchers("/api/config/**").hasAnyRole("ADMIN", "SUPER_ADMIN")
                .antMatchers(org.springframework.http.HttpMethod.GET, "/api/orders").hasAnyRole("ADMIN", "SUPER_ADMIN")
                .antMatchers(org.springframework.http.HttpMethod.GET, "/api/orders/{id}").authenticated()
                .antMatchers(org.springframework.http.HttpMethod.GET, "/api/orders/user/**").authenticated()
                .antMatchers(org.springframework.http.HttpMethod.GET, "/api/orders/{id}/history").authenticated()
                .antMatchers(org.springframework.http.HttpMethod.POST, "/api/orders/**").authenticated()
                .antMatchers(org.springframework.http.HttpMethod.POST, "/api/payments/webhook").permitAll()
                .antMatchers(org.springframework.http.HttpMethod.POST, "/api/payments/demo-intent").authenticated()
                .antMatchers("/api/payments/**").authenticated()
                .antMatchers(HttpMethod.OPTIONS, "/**").permitAll()
                .anyRequest().authenticated();

        http.addFilterBefore(jwtAuthenticationFilter(), UsernamePasswordAuthenticationFilter.class);
        http.exceptionHandling().authenticationEntryPoint(customAuthEntryPoint);

        http.addFilterAfter(rateLimitFilter, JwtAuthenticationFilter.class); // Enabled rate limiting
        http.addFilterAfter(adminAuditFilter, RateLimitFilter.class);
        if (requireHttps) {
            http.requiresChannel().anyRequest().requiresSecure();
        }

        return http.build();
    }

    @Bean
    public RateLimitFilter rateLimitFilter(org.springframework.data.redis.core.StringRedisTemplate redisTemplate,
            @Value("${app.rate-limit.enabled:true}") boolean enabled) {
        return new RateLimitFilter(redisTemplate, enabled);
    }

    @Bean
    public AdminAuditFilter adminAuditFilter(com.example.woodyzbackend.service.AdminAuditService auditService) {
        return new AdminAuditFilter(auditService);
    }

    @Bean
    public FilterRegistrationBean<JwtAuthenticationFilter> jwtFilterRegistration(
            JwtAuthenticationFilter filter) {
        return disabledServletRegistration(filter);
    }

    @Bean
    public FilterRegistrationBean<RateLimitFilter> rateLimitFilterRegistration(RateLimitFilter filter) {
        return disabledServletRegistration(filter);
    }

    @Bean
    public FilterRegistrationBean<AdminAuditFilter> adminAuditFilterRegistration(AdminAuditFilter filter) {
        return disabledServletRegistration(filter);
    }

    @Bean
    public CorsConfigurationSource corsConfigurationSource(
            @Value("${app.cors.allowed-origins:}") String allowedOriginsCsv,
            @Value("${app.frontendOrigin:https://woodyz.in}") String frontendOrigin,
            @Value("${app.cors.allow-http-localhost:true}") boolean allowHttpLocalhost) {
        java.util.List<String> origins = new java.util.ArrayList<>();
        if (allowedOriginsCsv != null && !allowedOriginsCsv.isBlank()) {
            for (String origin : allowedOriginsCsv.split(",")) {
                String trimmed = origin.trim();
                if (!trimmed.isEmpty() && !"*".equals(trimmed)) {
                    origins.add(trimmed);
                }
            }
        }
        if (frontendOrigin != null && !frontendOrigin.isBlank() && !"*".equals(frontendOrigin.trim())
                && !origins.contains(frontendOrigin.trim())) {
            origins.add(frontendOrigin.trim());
        }
        if (allowHttpLocalhost) {
            if (!origins.contains("http://localhost:3000")) origins.add("http://localhost:3000");
            if (!origins.contains("http://127.0.0.1:3000")) origins.add("http://127.0.0.1:3000");
        }
        CorsConfiguration config = new CorsConfiguration();
        config.setAllowedOrigins(origins);
        config.setAllowedMethods(java.util.List.of("GET", "POST", "PUT", "DELETE", "OPTIONS"));
        config.setAllowedHeaders(java.util.List.of("Authorization", "Content-Type", "Idempotency-Key"));
        config.setAllowCredentials(true);
        UrlBasedCorsConfigurationSource source = new UrlBasedCorsConfigurationSource();
        source.registerCorsConfiguration("/**", config);
        return source;
    }

    private <T extends javax.servlet.Filter> FilterRegistrationBean<T> disabledServletRegistration(T filter) {
        FilterRegistrationBean<T> registration = new FilterRegistrationBean<>(filter);
        registration.setEnabled(false);
        return registration;
    }
}
