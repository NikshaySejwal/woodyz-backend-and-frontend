package com.example.woodyzbackend.dto;

import java.math.BigDecimal;
import java.time.LocalDate;

import javax.validation.constraints.DecimalMin;
import javax.validation.constraints.NotBlank;
import javax.validation.constraints.Size;

public class ManufacturingJobUpdateDTO {

    @NotBlank
    private String status;
    private LocalDate targetDeliveryDate;
    private LocalDate actualDeliveryDate;
    @Size(max = 5000)
    private String materialNotes;
    @DecimalMin(value = "0.00")
    private BigDecimal estimatedMaterialCost;
    @DecimalMin(value = "0.00")
    private BigDecimal actualMaterialCost;

    public String getStatus() { return status; }
    public void setStatus(String status) { this.status = status; }
    public LocalDate getTargetDeliveryDate() { return targetDeliveryDate; }
    public void setTargetDeliveryDate(LocalDate targetDeliveryDate) { this.targetDeliveryDate = targetDeliveryDate; }
    public LocalDate getActualDeliveryDate() { return actualDeliveryDate; }
    public void setActualDeliveryDate(LocalDate actualDeliveryDate) { this.actualDeliveryDate = actualDeliveryDate; }
    public String getMaterialNotes() { return materialNotes; }
    public void setMaterialNotes(String materialNotes) { this.materialNotes = materialNotes; }
    public BigDecimal getEstimatedMaterialCost() { return estimatedMaterialCost; }
    public void setEstimatedMaterialCost(BigDecimal estimatedMaterialCost) { this.estimatedMaterialCost = estimatedMaterialCost; }
    public BigDecimal getActualMaterialCost() { return actualMaterialCost; }
    public void setActualMaterialCost(BigDecimal actualMaterialCost) { this.actualMaterialCost = actualMaterialCost; }
}
