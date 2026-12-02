package com.example.woodyzbackend.dto;

import java.math.BigDecimal;

import javax.validation.constraints.DecimalMin;
import javax.validation.constraints.NotNull;

public class PurchaseOrderLineDTO {
    @NotNull private Long inventoryItemId;
    @NotNull @DecimalMin("0.001") private BigDecimal quantity;
    @NotNull @DecimalMin("0.00") private BigDecimal unitCost;
    @NotNull @DecimalMin("0.00") private BigDecimal taxRatePercent;

    public Long getInventoryItemId() { return inventoryItemId; }
    public void setInventoryItemId(Long inventoryItemId) { this.inventoryItemId = inventoryItemId; }
    public BigDecimal getQuantity() { return quantity; }
    public void setQuantity(BigDecimal quantity) { this.quantity = quantity; }
    public BigDecimal getUnitCost() { return unitCost; }
    public void setUnitCost(BigDecimal unitCost) { this.unitCost = unitCost; }
    public BigDecimal getTaxRatePercent() { return taxRatePercent; }
    public void setTaxRatePercent(BigDecimal taxRatePercent) { this.taxRatePercent = taxRatePercent; }
}
