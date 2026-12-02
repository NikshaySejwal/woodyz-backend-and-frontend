package com.example.woodyzbackend.entity;

import java.math.BigDecimal;
import java.time.LocalDateTime;

import javax.persistence.Column;
import javax.persistence.Entity;
import javax.persistence.GeneratedValue;
import javax.persistence.GenerationType;
import javax.persistence.Id;
import javax.persistence.Table;

@Entity
@Table(name = "stock_movements")
public class StockMovement {
    @Id
    @GeneratedValue(strategy = GenerationType.IDENTITY)
    private Long id;
    @Column(nullable = false, updatable = false)
    private Long inventoryItemId;
    @Column(nullable = false, updatable = false, length = 32)
    private String movementType;
    @Column(nullable = false, updatable = false, precision = 14, scale = 3)
    private BigDecimal quantityDelta;
    @Column(nullable = false, updatable = false, length = 500)
    private String reason;
    @Column(updatable = false, length = 40)
    private String referenceType;
    @Column(updatable = false)
    private Long referenceId;
    @Column(nullable = false, updatable = false, length = 120)
    private String actorUsername;
    @Column(nullable = false, updatable = false)
    private LocalDateTime createdAt = LocalDateTime.now();

    protected StockMovement() {}

    public StockMovement(Long inventoryItemId, String movementType, BigDecimal quantityDelta, String reason,
            String referenceType, Long referenceId, String actorUsername) {
        this.inventoryItemId = inventoryItemId;
        this.movementType = movementType;
        this.quantityDelta = quantityDelta;
        this.reason = reason;
        this.referenceType = referenceType;
        this.referenceId = referenceId;
        this.actorUsername = actorUsername;
    }

    public Long getId() { return id; }
    public Long getInventoryItemId() { return inventoryItemId; }
    public String getMovementType() { return movementType; }
    public BigDecimal getQuantityDelta() { return quantityDelta; }
    public String getReason() { return reason; }
    public String getReferenceType() { return referenceType; }
    public Long getReferenceId() { return referenceId; }
    public String getActorUsername() { return actorUsername; }
    public LocalDateTime getCreatedAt() { return createdAt; }
}
