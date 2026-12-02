package com.example.woodyzbackend.repository;

import java.util.Optional;

import org.springframework.data.domain.Page;
import org.springframework.data.domain.Pageable;
import org.springframework.data.jpa.repository.JpaRepository;
import org.springframework.data.jpa.repository.Query;
import org.springframework.data.repository.query.Param;
import org.springframework.stereotype.Repository;

import com.example.woodyzbackend.entity.Order;

@Repository
public interface OrderRepository extends JpaRepository<Order, Long> {

    Iterable<Order> findByUserId(Long userId);
    Page<Order> findByUserId(Long userId, Pageable pageable);

    Optional<Order> findByPaymentIntentId(String paymentIntentId);

    @Query("SELECT o FROM Order o WHERE LOWER(COALESCE(o.customerEmail, '')) LIKE LOWER(CONCAT('%', :query, '%')) "
            + "OR LOWER(COALESCE(o.status, '')) LIKE LOWER(CONCAT('%', :query, '%'))")
    Page<Order> searchAdminOrders(@Param("query") String query, Pageable pageable);
}
