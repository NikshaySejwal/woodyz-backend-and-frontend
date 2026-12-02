package com.example.woodyzbackend.repository;

import org.springframework.stereotype.Repository;
import org.springframework.data.domain.Page;
import org.springframework.data.domain.Pageable;
import org.springframework.data.jpa.repository.JpaRepository;
import org.springframework.data.jpa.repository.Query;
import org.springframework.data.repository.query.Param;

import com.example.woodyzbackend.entity.ManufacturingQuoteRequest;

@Repository
public interface ManufacturingQuoteRequestRepository extends JpaRepository<ManufacturingQuoteRequest, Long> {
    java.util.List<ManufacturingQuoteRequest> findTop50ByOrderByCreatedAtDesc();

    @Query("SELECT q FROM ManufacturingQuoteRequest q WHERE "
            + "LOWER(COALESCE(q.name, '')) LIKE LOWER(CONCAT('%', :query, '%')) "
            + "OR LOWER(COALESCE(q.company, '')) LIKE LOWER(CONCAT('%', :query, '%')) "
            + "OR LOWER(COALESCE(q.productType, '')) LIKE LOWER(CONCAT('%', :query, '%')) "
            + "OR LOWER(COALESCE(q.email, '')) LIKE LOWER(CONCAT('%', :query, '%'))")
    Page<ManufacturingQuoteRequest> search(@Param("query") String query, Pageable pageable);
}
