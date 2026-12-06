package com.example.woodyzbackend.entity;

import java.math.BigDecimal;
import java.util.ArrayList;
import java.util.List;

import javax.persistence.CollectionTable;
import javax.persistence.Column;
import javax.persistence.ElementCollection;
import javax.persistence.Entity;
import javax.persistence.FetchType;
import javax.persistence.GeneratedValue;
import javax.persistence.GenerationType;
import javax.persistence.Id;
import javax.persistence.JoinColumn;
import javax.persistence.Table;

@Entity
@Table(name = "manufacturing_catalog_items")
public class ManufacturingCatalogItem {

    @Id
    @GeneratedValue(strategy = GenerationType.IDENTITY)
    private Long id;

    @Column(nullable = false, length = 120)
    private String name;

    @Column(nullable = false, columnDefinition = "TEXT")
    private String description;

    @Column(name = "minimum_order_quantity", nullable = false)
    private Integer minOrderQuantity;

    @ElementCollection(fetch = FetchType.EAGER)
    @CollectionTable(name = "manufacturing_catalog_materials", joinColumns = @JoinColumn(name = "catalog_item_id"))
    @Column(name = "material", nullable = false, length = 120)
    private List<String> materials = new ArrayList<>();

    @Column(name = "base_price_min", nullable = false, precision = 12, scale = 2)
    private BigDecimal basePriceMin;

    @Column(name = "base_price_max", nullable = false, precision = 12, scale = 2)
    private BigDecimal basePriceMax;

    @Column(name = "lead_time", nullable = false, length = 120)
    private String leadTime;

    @Column(nullable = false)
    private boolean published;

    public Long getId() {
        return id;
    }

    public void setId(Long id) {
        this.id = id;
    }

    public String getName() {
        return name;
    }

    public void setName(String name) {
        this.name = name;
    }

    public String getDescription() {
        return description;
    }

    public void setDescription(String description) {
        this.description = description;
    }

    public Integer getMinOrderQuantity() {
        return minOrderQuantity;
    }

    public void setMinOrderQuantity(Integer minOrderQuantity) {
        this.minOrderQuantity = minOrderQuantity;
    }

    public List<String> getMaterials() {
        return materials;
    }

    public void setMaterials(List<String> materials) {
        this.materials.clear();
        this.materials.addAll(materials);
    }

    public BigDecimal getBasePriceMin() {
        return basePriceMin;
    }

    public void setBasePriceMin(BigDecimal basePriceMin) {
        this.basePriceMin = basePriceMin;
    }

    public BigDecimal getBasePriceMax() {
        return basePriceMax;
    }

    public void setBasePriceMax(BigDecimal basePriceMax) {
        this.basePriceMax = basePriceMax;
    }

    public String getLeadTime() {
        return leadTime;
    }

    public void setLeadTime(String leadTime) {
        this.leadTime = leadTime;
    }

    public boolean isPublished() {
        return published;
    }

    public void setPublished(boolean published) {
        this.published = published;
    }
}
