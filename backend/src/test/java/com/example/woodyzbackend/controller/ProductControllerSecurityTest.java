package com.example.woodyzbackend.controller;

import static org.mockito.Mockito.verify;
import static org.mockito.Mockito.verifyNoInteractions;
import static org.mockito.ArgumentMatchers.any;
import static org.mockito.Mockito.when;
import static org.springframework.security.test.web.servlet.request.SecurityMockMvcRequestPostProcessors.user;
import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.get;
import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.post;
import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.put;
import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.delete;
import static org.springframework.test.web.servlet.result.MockMvcResultMatchers.jsonPath;
import static org.springframework.test.web.servlet.result.MockMvcResultMatchers.status;

import java.util.List;

import org.junit.jupiter.api.Test;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.boot.test.autoconfigure.web.servlet.WebMvcTest;
import org.springframework.boot.test.mock.mockito.MockBean;
import org.springframework.context.annotation.Import;
import org.springframework.data.domain.PageImpl;
import org.springframework.data.domain.Pageable;
import org.springframework.test.context.TestPropertySource;
import org.springframework.test.web.servlet.MockMvc;
import org.springframework.http.MediaType;

import com.example.woodyzbackend.config.SecurityConfig;
import com.example.woodyzbackend.repository.CouponRepository;
import com.example.woodyzbackend.entity.Product;
import com.example.woodyzbackend.security.CustomAuthEntryPoint;
import com.example.woodyzbackend.security.JwtTokenProvider;
import com.example.woodyzbackend.security.PostgresRlsContext;
import com.example.woodyzbackend.service.ProductImageStorageService;
import com.example.woodyzbackend.service.ProductService;
import com.example.woodyzbackend.service.CouponService;

@WebMvcTest({ProductController.class, CouponController.class})
@Import({SecurityConfig.class, CustomAuthEntryPoint.class})
@TestPropertySource(properties = {"app.security.require-https=false", "app.rate-limit.enabled=false"})
class ProductControllerSecurityTest {

    @Autowired
    private MockMvc mockMvc;

    @MockBean
    private ProductService productService;

    @MockBean
    private CouponRepository couponRepository;

    @MockBean
    private CouponService couponService;

    @MockBean
    @SuppressWarnings("unused")
    private ProductImageStorageService productImageStorageService;

    @MockBean
    @SuppressWarnings("unused")
    private PostgresRlsContext rlsContext;

    @MockBean
    @SuppressWarnings("unused")
    private org.springframework.data.redis.core.StringRedisTemplate redisTemplate;

    @MockBean
    @SuppressWarnings("unused")
    private com.example.woodyzbackend.service.AdminAuditService adminAuditService;

    @MockBean
    private JwtTokenProvider jwtTokenProvider;

    @MockBean
    private org.springframework.security.core.userdetails.UserDetailsService userDetailsService;

    @Test
    void onlyAdminsCanListDraftProducts() throws Exception {
        mockMvc.perform(get("/api/products/admin"))
                .andExpect(status().isUnauthorized());

        mockMvc.perform(get("/api/products/admin").with(user("customer").roles("USER")))
                .andExpect(status().isForbidden());

        verifyNoInteractions(productService);
    }

    @Test
    void adminsCanListDraftProducts() throws Exception {
        Product draft = new Product();
        draft.setName("Draft product");
        draft.setPublished(Boolean.FALSE);
        when(productService.getAllProducts(any(Pageable.class))).thenReturn(new PageImpl<>(List.of(draft)));

        mockMvc.perform(get("/api/products/admin").with(user("admin").roles("ADMIN")))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$[0].name").value("Draft product"))
                .andExpect(jsonPath("$[0].published").value(false));

        verify(productService).getAllProducts(any(Pageable.class));
    }

    @Test
    void validBearerTokenAuthenticatesAdminRequest() throws Exception {
        org.springframework.security.core.userdetails.UserDetails admin =
                org.springframework.security.core.userdetails.User.withUsername("admin")
                        .password("unused")
                        .roles("ADMIN")
                        .build();
        when(jwtTokenProvider.validateJwtToken("test-token")).thenReturn(true);
        when(jwtTokenProvider.getUsernameFromJwtToken("test-token")).thenReturn("admin");
        when(userDetailsService.loadUserByUsername("admin")).thenReturn(admin);
        when(productService.getAllProducts(any(Pageable.class))).thenReturn(new PageImpl<>(List.of()));

        mockMvc.perform(get("/api/products/admin").header("Authorization", "Bearer test-token"))
                .andExpect(status().isOk());

        verify(productService).getAllProducts(any(Pageable.class));
    }

    @Test
    void publicProductResponseDoesNotExposeStock() throws Exception {
        Product product = new Product();
        product.setName("Board");
        product.setStockQuantity(12);
        when(productService.getProductById(7L)).thenReturn(product);

        mockMvc.perform(get("/api/products/7"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.stockQuantity").doesNotExist());
    }

    @Test
    void productAndCouponMutationsRequireAdminRole() throws Exception {
        String productJson = "{\"name\":\"Board\",\"description\":\"Wooden board\","
                + "\"price\":20,\"published\":false,\"stockQuantity\":12}";
        String couponJson = "{\"code\":\"WELCOME15\",\"discountPercent\":15,\"active\":true}";

        for (org.springframework.test.web.servlet.request.MockHttpServletRequestBuilder request : List.of(
                post("/api/products/").contentType(MediaType.APPLICATION_JSON).content(productJson),
                put("/api/products/7").contentType(MediaType.APPLICATION_JSON).content(productJson),
                delete("/api/products/7"),
                post("/api/coupons").contentType(MediaType.APPLICATION_JSON).content(couponJson),
                put("/api/coupons/7").contentType(MediaType.APPLICATION_JSON).content(couponJson),
                delete("/api/coupons/7"))) {
            mockMvc.perform(request).andExpect(status().isUnauthorized());
            mockMvc.perform(request.with(user("customer").roles("USER")))
                    .andExpect(status().isForbidden());
        }

        verifyNoInteractions(productService, couponRepository, couponService);
    }
}
