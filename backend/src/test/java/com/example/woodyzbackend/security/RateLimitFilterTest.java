package com.example.woodyzbackend.security;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.List;

import javax.servlet.FilterChain;

import org.junit.jupiter.api.Test;
import org.springframework.data.redis.RedisConnectionFailureException;
import org.springframework.data.redis.core.StringRedisTemplate;
import org.springframework.data.redis.core.script.RedisScript;
import org.springframework.mock.web.MockHttpServletRequest;
import org.springframework.mock.web.MockHttpServletResponse;

class RateLimitFilterTest {

    @Test
    void rejectsRequestsOverLoginLimit() throws Exception {
        StringRedisTemplate redisTemplate = new CountingRedisTemplate(6L);
        RateLimitFilter filter = new RateLimitFilter(redisTemplate, true);
        MockHttpServletRequest request = new MockHttpServletRequest("POST", "/api/auth/login");
        request.setRemoteAddr("127.0.0.1");
        MockHttpServletResponse response = new MockHttpServletResponse();
        FilterChain chain = (servletRequest, servletResponse) -> {
            throw new AssertionError("Over-limit requests must not reach the application");
        };

        filter.doFilter(request, response, chain);

        assertEquals(429, response.getStatus());
        assertEquals("900", response.getHeader("Retry-After"));
    }

    @Test
    void allowsRequestsAtLoginLimit() throws Exception {
        StringRedisTemplate redisTemplate = new CountingRedisTemplate(5L);
        RateLimitFilter filter = new RateLimitFilter(redisTemplate, true);
        MockHttpServletRequest request = new MockHttpServletRequest("POST", "/api/auth/login");
        request.setRemoteAddr("127.0.0.1");
        MockHttpServletResponse response = new MockHttpServletResponse();
        int[] calls = {0};
        FilterChain chain = (servletRequest, servletResponse) -> calls[0]++;

        filter.doFilter(request, response, chain);

        assertEquals(1, calls[0]);
    }

    @Test
    void appliesRateLimitToPaymentWebhook() throws Exception {
        StringRedisTemplate redisTemplate = new CountingRedisTemplate(121L);
        RateLimitFilter filter = new RateLimitFilter(redisTemplate, true);
        MockHttpServletRequest request = new MockHttpServletRequest("POST", "/api/payments/webhook");
        request.setRemoteAddr("127.0.0.1");
        MockHttpServletResponse response = new MockHttpServletResponse();
        FilterChain chain = (servletRequest, servletResponse) -> {
            throw new AssertionError("Over-limit webhook requests must not reach the application");
        };

        filter.doFilter(request, response, chain);

        assertEquals(429, response.getStatus());
        assertEquals("60", response.getHeader("Retry-After"));
    }

    @Test
    void rejectsRequestsOverForgotPasswordLimit() throws Exception {
        StringRedisTemplate redisTemplate = new CountingRedisTemplate(6L);
        RateLimitFilter filter = new RateLimitFilter(redisTemplate, true);
        MockHttpServletRequest request = new MockHttpServletRequest("POST", "/api/auth/forgot-password");
        request.setRemoteAddr("127.0.0.1");
        MockHttpServletResponse response = new MockHttpServletResponse();
        FilterChain chain = (servletRequest, servletResponse) -> {
            throw new AssertionError("Over-limit forgot-password requests must not reach the application");
        };

        filter.doFilter(request, response, chain);

        assertEquals(429, response.getStatus());
        assertEquals("900", response.getHeader("Retry-After"));
    }

    @Test
    void rateLimitsRegistrationAndManufacturingQuoteSubmissions() throws Exception {
        for (String path : List.of("/api/auth/signup", "/api/manufacturing/quotes")) {
            RateLimitFilter filter = new RateLimitFilter(new CountingRedisTemplate(11L), true);
            MockHttpServletRequest request = new MockHttpServletRequest("POST", path);
            request.setRemoteAddr("127.0.0.1");
            MockHttpServletResponse response = new MockHttpServletResponse();
            FilterChain chain = (servletRequest, servletResponse) -> {
                throw new AssertionError("Over-limit public requests must not reach the application");
            };

            filter.doFilter(request, response, chain);

            assertEquals(429, response.getStatus(), path);
            assertEquals("900", response.getHeader("Retry-After"), path);
        }
    }

    @Test
    void appliesTighterRateLimitToCheckoutAndSearch() throws Exception {
        for (String path : List.of("/api/payments/create-payment-intent", "/api/orders")) {
            RateLimitFilter filter = new RateLimitFilter(new CountingRedisTemplate(16L), true);
            MockHttpServletRequest request = new MockHttpServletRequest("POST", path);
            request.setRemoteAddr("127.0.0.1");
            MockHttpServletResponse response = new MockHttpServletResponse();
            FilterChain chain = (servletRequest, servletResponse) -> {
                throw new AssertionError("Over-limit checkout requests must not reach the application");
            };

            filter.doFilter(request, response, chain);

            assertEquals(429, response.getStatus(), path);
            assertEquals("60", response.getHeader("Retry-After"), path);
        }

        RateLimitFilter searchFilter = new RateLimitFilter(new CountingRedisTemplate(31L), true);
        MockHttpServletRequest searchRequest = new MockHttpServletRequest("GET", "/api/products");
        searchRequest.setParameter("q", "blocks");
        searchRequest.setRemoteAddr("127.0.0.1");
        MockHttpServletResponse searchResponse = new MockHttpServletResponse();
        FilterChain searchChain = (servletRequest, servletResponse) -> {
            throw new AssertionError("Over-limit search requests must not reach the application");
        };

        searchFilter.doFilter(searchRequest, searchResponse, searchChain);

        assertEquals(429, searchResponse.getStatus());
        assertEquals("60", searchResponse.getHeader("Retry-After"));
    }

    @Test
    void failsClosedWhenRedisIsUnavailableAndRecoversWhenItReturns() throws Exception {
        RateLimitFilter filter = new RateLimitFilter(new RecoveringRedisTemplate(), true);
        int[] calls = {0};
        FilterChain chain = (servletRequest, servletResponse) -> calls[0]++;
        MockHttpServletResponse unavailableResponse = new MockHttpServletResponse();

        filter.doFilter(new MockHttpServletRequest("GET", "/api/products/categories"),
                unavailableResponse, chain);

        assertEquals(503, unavailableResponse.getStatus());
        assertEquals(0, calls[0]);

        MockHttpServletResponse recoveredResponse = new MockHttpServletResponse();
        filter.doFilter(new MockHttpServletRequest("GET", "/api/products/categories"),
                recoveredResponse, chain);

        assertEquals(200, recoveredResponse.getStatus());
        assertEquals(1, calls[0]);
    }

    private static final class CountingRedisTemplate extends StringRedisTemplate {
        private final Long count;

        private CountingRedisTemplate(Long count) {
            this.count = count;
        }

        @Override
        public <T> T execute(RedisScript<T> script, List<String> keys, Object... args) {
            return (T) count;
        }
    }

    private static final class RecoveringRedisTemplate extends StringRedisTemplate {
        private int calls;

        @Override
        public <T> T execute(RedisScript<T> script, List<String> keys, Object... args) {
            if (calls++ == 0) {
                throw new RedisConnectionFailureException("Redis unavailable");
            }
            return (T) Long.valueOf(1);
        }
    }
}
