package com.example.woodyzbackend.dto;

import java.math.BigDecimal;
import java.util.List;

import javax.validation.Valid;
import javax.validation.constraints.DecimalMin;
import javax.validation.constraints.NotEmpty;
import javax.validation.constraints.NotNull;

public class PurchaseOrderReceiptDTO {
    @NotEmpty private List<@Valid LineReceipt> lines;
    public List<LineReceipt> getLines() { return lines; }
    public void setLines(List<LineReceipt> lines) { this.lines = lines; }

    public static class LineReceipt {
        @NotNull private Long lineId;
        @NotNull @DecimalMin("0.001") private BigDecimal quantity;
        public Long getLineId() { return lineId; }
        public void setLineId(Long lineId) { this.lineId = lineId; }
        public BigDecimal getQuantity() { return quantity; }
        public void setQuantity(BigDecimal quantity) { this.quantity = quantity; }
    }
}
