package com.example.woodyzbackend.controller;

import static org.mockito.ArgumentMatchers.any;
import static org.mockito.ArgumentMatchers.eq;
import static org.mockito.Mockito.verifyNoInteractions;
import static org.mockito.Mockito.when;
import static org.springframework.security.test.web.servlet.request.SecurityMockMvcRequestPostProcessors.user;
import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.get;
import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.post;
import static org.springframework.test.web.servlet.result.MockMvcResultMatchers.status;

import org.junit.jupiter.api.Test;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.boot.test.autoconfigure.web.servlet.WebMvcTest;
import org.springframework.boot.test.mock.mockito.MockBean;
import org.springframework.context.annotation.Import;
import org.springframework.data.redis.core.StringRedisTemplate;
import org.springframework.http.MediaType;
import org.springframework.security.core.userdetails.UserDetailsService;
import org.springframework.test.context.TestPropertySource;
import org.springframework.test.web.servlet.MockMvc;

import com.example.woodyzbackend.config.SecurityConfig;
import com.example.woodyzbackend.entity.Order;
import com.example.woodyzbackend.repository.ProductRepository;
import com.example.woodyzbackend.security.CustomAuthEntryPoint;
import com.example.woodyzbackend.security.JwtTokenProvider;
import com.example.woodyzbackend.security.PostgresRlsContext;
import com.example.woodyzbackend.service.AdminAuditService;
import com.example.woodyzbackend.service.CouponService;
import com.example.woodyzbackend.service.OrderService;
import com.example.woodyzbackend.service.StripeService;
import com.example.woodyzbackend.service.StripeWebhookService;
import com.stripe.exception.SignatureVerificationException;

@WebMvcTest({OrderController.class, PaymentController.class})
@Import({SecurityConfig.class, CustomAuthEntryPoint.class})
@TestPropertySource(properties = {"app.security.require-https=false", "app.rate-limit.enabled=false"})
@SuppressWarnings("null")
class OrderAndWebhookSecurityTest {

    @Autowired
    private MockMvc mockMvc;

    @MockBean
    private OrderService orderService;

    @MockBean
    private StripeService stripeService;

    @MockBean
    private ProductRepository productRepository;

    @MockBean
    private CouponService couponService;

    @MockBean
    private StripeWebhookService stripeWebhookService;

    @MockBean
    @SuppressWarnings("unused")
    private PostgresRlsContext rlsContext;

    @MockBean
    @SuppressWarnings("unused")
    private StringRedisTemplate redisTemplate;

    @MockBean
    @SuppressWarnings("unused")
    private AdminAuditService adminAuditService;

    @MockBean
    @SuppressWarnings("unused")
    private JwtTokenProvider jwtTokenProvider;

    @MockBean
    @SuppressWarnings("unused")
    private UserDetailsService userDetailsService;

    @Test
    void nonOwnerCannotReadAnotherUsersOrder() throws Exception {
        Order order = new Order();
        order.setId(42L);
        order.setUserId(99L);
        when(orderService.getOrderById(42L)).thenReturn(order);
        when(orderService.canAccessOrder(eq(order), any())).thenReturn(false);

        mockMvc.perform(get("/api/orders/42").with(user("attacker").roles("USER")))
                .andExpect(status().isForbidden());
    }

    @Test
    void nonOwnerCannotReadAnotherUsersOrderHistory() throws Exception {
        Order order = new Order();
        order.setId(42L);
        order.setUserId(99L);
        when(orderService.getOrderById(42L)).thenReturn(order);
        when(orderService.canAccessOrder(eq(order), any())).thenReturn(false);

        mockMvc.perform(get("/api/orders/42/history").with(user("attacker").roles("USER")))
                .andExpect(status().isForbidden());
    }

    @Test
    void regularUserCannotListAllOrders() throws Exception {
        mockMvc.perform(get("/api/orders").with(user("customer").roles("USER")))
                .andExpect(status().isForbidden());

        verifyNoInteractions(orderService);
    }

    @Test
    void webhookRejectsInvalidStripeSignature() throws Exception {
        when(stripeService.verifyWebhookEvent("{\"id\":\"evt_1\"}", "bad-sig"))
                .thenThrow(new SignatureVerificationException("Invalid signature", "bad-sig"));

        mockMvc.perform(post("/api/payments/webhook")
                .header("Stripe-Signature", "bad-sig")
                .contentType(MediaType.APPLICATION_JSON)
                .content("{\"id\":\"evt_1\"}"))
                .andExpect(status().isBadRequest());

        verifyNoInteractions(stripeWebhookService);
    }
}
