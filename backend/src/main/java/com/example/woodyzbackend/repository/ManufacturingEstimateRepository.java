package com.example.woodyzbackend.repository;

import java.util.List;

import org.springframework.data.domain.Page;
import org.springframework.data.domain.Pageable;
import org.springframework.data.jpa.repository.JpaRepository;
import org.springframework.data.jpa.repository.Query;
import org.springframework.data.repository.query.Param;

import com.example.woodyzbackend.entity.ManufacturingEstimate;

public interface ManufacturingEstimateRepository extends JpaRepository<ManufacturingEstimate, Long> {
    List<ManufacturingEstimate> findAllByOrderByCreatedAtDesc();

    @Query("SELECT e FROM ManufacturingEstimate e WHERE "
            + "LOWER(COALESCE(e.estimateNumber, '')) LIKE LOWER(CONCAT('%', :query, '%')) "
            + "OR LOWER(COALESCE(e.customerName, '')) LIKE LOWER(CONCAT('%', :query, '%'))")
    Page<ManufacturingEstimate> search(@Param("query") String query, Pageable pageable);
}
