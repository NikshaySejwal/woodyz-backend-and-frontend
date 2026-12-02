package com.example.woodyzbackend.repository;

import java.util.List;

import org.springframework.data.domain.Page;
import org.springframework.data.domain.Pageable;
import org.springframework.data.jpa.repository.JpaRepository;
import org.springframework.data.jpa.repository.Query;
import org.springframework.data.repository.query.Param;
import java.util.Optional;
import javax.persistence.LockModeType;
import org.springframework.data.jpa.repository.Lock;

import com.example.woodyzbackend.entity.ManufacturingInvoice;

public interface ManufacturingInvoiceRepository extends JpaRepository<ManufacturingInvoice, Long> {
    List<ManufacturingInvoice> findAllByOrderByCreatedAtDesc();
    Optional<ManufacturingInvoice> findByEstimateId(Long estimateId);
    List<ManufacturingInvoice> findAllByDocTypeOrderByCreatedAtDesc(String docType);
    long countByDocTypeAndStatusIn(String docType, List<String> statuses);
    boolean existsByPartyId(Long partyId);
    List<ManufacturingInvoice> findAllByPartyId(Long partyId);
    @Lock(LockModeType.PESSIMISTIC_WRITE)
    @Query("SELECT i FROM ManufacturingInvoice i WHERE i.id = :id")
    Optional<ManufacturingInvoice> findByIdForUpdate(@Param("id") Long id);

    @Query("SELECT i FROM ManufacturingInvoice i WHERE "
            + "LOWER(COALESCE(i.invoiceNumber, '')) LIKE LOWER(CONCAT('%', :query, '%')) "
            + "OR LOWER(COALESCE(i.customerName, '')) LIKE LOWER(CONCAT('%', :query, '%'))")
    Page<ManufacturingInvoice> search(@Param("query") String query, Pageable pageable);
}
