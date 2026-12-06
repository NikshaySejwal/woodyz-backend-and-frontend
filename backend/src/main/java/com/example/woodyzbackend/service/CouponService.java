package com.example.woodyzbackend.service;

import java.math.BigDecimal;
import java.math.RoundingMode;
import java.time.LocalDateTime;
import java.util.Optional;

import org.springframework.boot.ApplicationArguments;
import org.springframework.boot.ApplicationRunner;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

import com.example.woodyzbackend.entity.Coupon;
import com.example.woodyzbackend.repository.CouponRepository;

@Service
public class CouponService implements ApplicationRunner {

    private final CouponRepository repository;

    public CouponService(CouponRepository repository) {
        this.repository = repository;
    }

    @Override
    @Transactional
    public void run(ApplicationArguments args) {
        if (!repository.existsByCodeIgnoreCase("WELCOME15")) {
            Coupon welcome = new Coupon();
            welcome.setCode("WELCOME15");
            welcome.setDiscountPercent(15);
            welcome.setActive(true);
            repository.save(welcome);
        }
    }

    @Transactional(readOnly = true)
    public Optional<Coupon> findValid(String code) {
        if (code == null || code.isBlank()) {
            return Optional.empty();
        }
        LocalDateTime now = LocalDateTime.now();
        return repository.findByCodeIgnoreCase(code.trim())
                .filter(Coupon::isActive)
                .filter(coupon -> coupon.getExpiresAt() == null || !coupon.getExpiresAt().isBefore(now));
    }

    @Transactional(readOnly = true)
    public double discountedTotal(double subtotal, String code) {
        if (code == null || code.isBlank()) {
            return BigDecimal.valueOf(subtotal).setScale(2, RoundingMode.HALF_UP).doubleValue();
        }
        Coupon coupon = findValid(code)
                .orElseThrow(() -> new IllegalArgumentException("Coupon is invalid, inactive, or expired"));
        BigDecimal discount = BigDecimal.valueOf(coupon.getDiscountPercent()).movePointLeft(2);
        double total = BigDecimal.valueOf(subtotal).multiply(BigDecimal.ONE.subtract(discount))
                .setScale(2, RoundingMode.HALF_UP).doubleValue();
        if (total < 0.01) {
            throw new IllegalArgumentException("Coupon cannot reduce the order total below INR 0.01");
        }
        return total;
    }
}
