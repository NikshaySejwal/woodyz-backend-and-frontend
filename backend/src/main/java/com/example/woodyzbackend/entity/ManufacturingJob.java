package com.example.woodyzbackend.entity;

import java.math.BigDecimal;
import java.time.LocalDate;
import java.time.LocalDateTime;

import javax.persistence.Column;
import javax.persistence.Entity;
import javax.persistence.GeneratedValue;
import javax.persistence.GenerationType;
import javax.persistence.Id;
import javax.persistence.Table;

@Entity
@Table(name = "manufacturing_jobs")
public class ManufacturingJob {

    @Id
    @GeneratedValue(strategy = GenerationType.IDENTITY)
    private Long id;

    @Column(unique = true)
    private String jobNumber;

    @Column(nullable = false, unique = true)
    private Long estimateId;

    @Column(nullable = false)
    private String status = "NOT_STARTED";

    private LocalDate targetDeliveryDate;
    private LocalDate actualDeliveryDate;

    @Column(columnDefinition = "TEXT")
    private String materialNotes;

    @Column(precision = 14, scale = 2)
    private BigDecimal estimatedMaterialCost;

    @Column(precision = 14, scale = 2)
    private BigDecimal actualMaterialCost;

    @Column(nullable = false)
    private LocalDateTime updatedAt = LocalDateTime.now();

    public Long getId() { return id; }
    public void setId(Long id) { this.id = id; }
    public String getJobNumber() { return jobNumber; }
    public void setJobNumber(String jobNumber) { this.jobNumber = jobNumber; }
    public Long getEstimateId() { return estimateId; }
    public void setEstimateId(Long estimateId) { this.estimateId = estimateId; }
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
    public LocalDateTime getUpdatedAt() { return updatedAt; }
    public void setUpdatedAt(LocalDateTime updatedAt) { this.updatedAt = updatedAt; }
}
