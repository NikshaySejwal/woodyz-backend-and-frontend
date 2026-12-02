package com.example.woodyzbackend.repository;

import java.util.List;

import org.springframework.data.jpa.repository.JpaRepository;

import com.example.woodyzbackend.entity.PurchaseOrderLine;

public interface PurchaseOrderLineRepository extends JpaRepository<PurchaseOrderLine, Long> {
    List<PurchaseOrderLine> findAllByPurchaseOrderIdOrderByIdAsc(Long purchaseOrderId);
}
