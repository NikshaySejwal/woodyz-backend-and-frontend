package com.example.woodyzbackend.service;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.mockito.Mockito.mock;
import static org.mockito.Mockito.verify;
import static org.mockito.Mockito.when;

import java.util.Optional;

import org.junit.jupiter.api.Test;

import com.example.woodyzbackend.entity.Coupon;
import com.example.woodyzbackend.repository.CouponRepository;

class CouponServiceTest {

    @Test
    void appliesActiveCouponToServerCalculatedSubtotal() {
        CouponRepository repository = mock(CouponRepository.class);
        CouponService service = new CouponService(repository);
        Coupon coupon = new Coupon();
        coupon.setCode("WELCOME15");
        coupon.setDiscountPercent(15);
        when(repository.findByCodeIgnoreCase("WELCOME15")).thenReturn(Optional.of(coupon));

        assertEquals(85.0, service.discountedTotal(100.0, " WELCOME15 "), 0.001);
    }

    @Test
    void rejectsUnknownCoupon() {
        CouponRepository repository = mock(CouponRepository.class);
        CouponService service = new CouponService(repository);
        when(repository.findByCodeIgnoreCase("INVALID")).thenReturn(Optional.empty());

        assertEquals("Coupon is invalid, inactive, or expired",
                assertThrows(IllegalArgumentException.class,
                        () -> service.discountedTotal(100.0, "INVALID")).getMessage());
    }

    @Test
    void seedsWelcomeCouponOnlyWhenMissing() throws Exception {
        CouponRepository repository = mock(CouponRepository.class);
        CouponService service = new CouponService(repository);
        when(repository.existsByCodeIgnoreCase("WELCOME15")).thenReturn(false);

        service.run(mock(org.springframework.boot.ApplicationArguments.class));

        org.mockito.ArgumentCaptor<Coupon> captor = org.mockito.ArgumentCaptor.forClass(Coupon.class);
        verify(repository).save(captor.capture());
        assertEquals("WELCOME15", captor.getValue().getCode());
        assertEquals(15, captor.getValue().getDiscountPercent());
        org.junit.jupiter.api.Assertions.assertTrue(captor.getValue().isActive());
    }
}
