package com.example.woodyzbackend.repository;

import org.springframework.data.jpa.repository.JpaRepository;
import org.springframework.stereotype.Repository;

import com.example.woodyzbackend.entity.Coupon;

@Repository
public interface CouponRepository extends JpaRepository<Coupon, Long> {

    boolean existsByCodeIgnoreCase(String code);

    java.util.Optional<com.example.woodyzbackend.entity.Coupon> findByCodeIgnoreCase(String code);
}
