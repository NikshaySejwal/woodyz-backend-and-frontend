package com.example.woodyzbackend.repository;

import java.util.List;

import org.springframework.data.domain.Pageable;
import org.springframework.data.jpa.repository.JpaRepository;

import com.example.woodyzbackend.entity.StockMovement;

public interface StockMovementRepository extends JpaRepository<StockMovement, Long> {
    List<StockMovement> findAllByOrderByCreatedAtDesc(Pageable pageable);
    List<StockMovement> findAllByInventoryItemIdOrderByCreatedAtDesc(Long inventoryItemId, Pageable pageable);
    List<StockMovement> findAllByMovementTypeOrderByCreatedAtDesc(String movementType, Pageable pageable);
}
