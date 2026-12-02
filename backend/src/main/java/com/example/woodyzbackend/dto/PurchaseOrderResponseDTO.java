package com.example.woodyzbackend.dto;

import java.math.BigDecimal;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.util.List;

import com.example.woodyzbackend.entity.PurchaseOrder;
import com.example.woodyzbackend.entity.PurchaseOrderLine;

public class PurchaseOrderResponseDTO {
    private Long id;
    private String poNumber;
    private Long supplierId;
    private String supplierName;
    private String status;
    private LocalDate expectedDate;
    private BigDecimal subtotal;
    private BigDecimal taxTotal;
    private BigDecimal grandTotal;
    private LocalDateTime createdAt;
    private List<PurchaseOrderLine> lines;

    public static PurchaseOrderResponseDTO from(PurchaseOrder po, String supplierName, List<PurchaseOrderLine> lines) {
        PurchaseOrderResponseDTO dto = new PurchaseOrderResponseDTO();
        dto.id = po.getId();
        dto.poNumber = po.getPoNumber();
        dto.supplierId = po.getSupplierId();
        dto.supplierName = supplierName;
        dto.status = po.getStatus();
        dto.expectedDate = po.getExpectedDate();
        dto.subtotal = po.getSubtotal();
        dto.taxTotal = po.getTaxTotal();
        dto.grandTotal = po.getGrandTotal();
        dto.createdAt = po.getCreatedAt();
        dto.lines = lines;
        return dto;
    }

    public Long getId() { return id; }
    public String getPoNumber() { return poNumber; }
    public Long getSupplierId() { return supplierId; }
    public String getSupplierName() { return supplierName; }
    public String getStatus() { return status; }
    public LocalDate getExpectedDate() { return expectedDate; }
    public BigDecimal getSubtotal() { return subtotal; }
    public BigDecimal getTaxTotal() { return taxTotal; }
    public BigDecimal getGrandTotal() { return grandTotal; }
    public LocalDateTime getCreatedAt() { return createdAt; }
    public List<PurchaseOrderLine> getLines() { return lines; }
}
