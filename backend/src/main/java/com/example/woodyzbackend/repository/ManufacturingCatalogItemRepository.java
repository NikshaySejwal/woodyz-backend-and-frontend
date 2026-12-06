package com.example.woodyzbackend.repository;

import java.util.List;

import org.springframework.data.jpa.repository.JpaRepository;
import org.springframework.stereotype.Repository;

import com.example.woodyzbackend.entity.ManufacturingCatalogItem;

@Repository
public interface ManufacturingCatalogItemRepository extends JpaRepository<ManufacturingCatalogItem, Long> {
    List<ManufacturingCatalogItem> findAllByOrderByNameAsc();

    List<ManufacturingCatalogItem> findAllByPublishedTrueOrderByNameAsc();
}
