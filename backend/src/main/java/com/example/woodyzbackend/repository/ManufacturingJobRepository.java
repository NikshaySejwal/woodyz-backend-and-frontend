package com.example.woodyzbackend.repository;

import java.util.List;
import java.util.Optional;

import org.springframework.data.domain.Page;
import org.springframework.data.domain.Pageable;
import org.springframework.data.jpa.repository.JpaRepository;
import org.springframework.data.jpa.repository.Query;
import org.springframework.data.repository.query.Param;

import com.example.woodyzbackend.entity.ManufacturingJob;

public interface ManufacturingJobRepository extends JpaRepository<ManufacturingJob, Long> {
    List<ManufacturingJob> findAllByOrderByUpdatedAtDesc();
    Optional<ManufacturingJob> findByEstimateId(Long estimateId);

    @Query("SELECT j FROM ManufacturingJob j WHERE "
            + "LOWER(COALESCE(j.jobNumber, '')) LIKE LOWER(CONCAT('%', :query, '%'))")
    Page<ManufacturingJob> search(@Param("query") String query, Pageable pageable);
}
