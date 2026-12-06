package com.example.woodyzbackend.dto;

import java.math.BigDecimal;
import java.util.List;

import javax.validation.constraints.DecimalMin;
import javax.validation.constraints.Digits;
import javax.validation.constraints.Max;
import javax.validation.constraints.Min;
import javax.validation.constraints.NotBlank;
import javax.validation.constraints.NotEmpty;
import javax.validation.constraints.NotNull;
import javax.validation.constraints.Size;

public class ManufacturingCatalogItemDTO {

    private Long id;

    @NotBlank
    @Size(max = 120)
    private String name;

    @NotBlank
    @Size(max = 2000)
    private String description;

    @NotNull
    @Min(1)
    @Max(1000000)
    private Integer minOrderQuantity;

    @NotEmpty
    @Size(max = 20)
    private List<@NotBlank @Size(max = 120) String> materials;

    @NotNull
    @DecimalMin("0.01")
    @Digits(integer = 10, fraction = 2)
    private BigDecimal basePriceMin;

    @NotNull
    @DecimalMin("0.01")
    @Digits(integer = 10, fraction = 2)
    private BigDecimal basePriceMax;

    @NotBlank
    @Size(max = 120)
    private String leadTime;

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
        this.name = trim(name);
    }

    public String getDescription() {
        return description;
    }

    public void setDescription(String description) {
        this.description = trim(description);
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
        this.materials = materials == null ? null : materials.stream()
                .map(ManufacturingCatalogItemDTO::trim)
                .collect(java.util.stream.Collectors.toList());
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
        this.leadTime = trim(leadTime);
    }

    public boolean isPublished() {
        return published;
    }

    public void setPublished(boolean published) {
        this.published = published;
    }

    private static String trim(String value) {
        return value == null ? null : value.trim();
    }
}
