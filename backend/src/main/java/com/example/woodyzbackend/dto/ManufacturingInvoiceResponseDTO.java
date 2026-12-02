package com.example.woodyzbackend.dto;

import java.io.IOException;
import java.math.BigDecimal;
import java.time.LocalDateTime;
import java.util.List;

import com.example.woodyzbackend.entity.ManufacturingInvoice;
import com.fasterxml.jackson.databind.ObjectMapper;

public class ManufacturingInvoiceResponseDTO {

    private Long id;
    private String invoiceNumber;
    private Long estimateId;
    private String customerName;
    private String customerGstin;
    private String taxMode;
    private List<ManufacturingEstimateLineDTO> lineItems;
    private BigDecimal subtotal;
    private BigDecimal cgst;
    private BigDecimal sgst;
    private BigDecimal igst;
    private BigDecimal total;
    private String status;
    private LocalDateTime createdAt;

    public static ManufacturingInvoiceResponseDTO from(ManufacturingInvoice entity, ObjectMapper mapper) {
        ManufacturingInvoiceResponseDTO dto = new ManufacturingInvoiceResponseDTO();
        dto.id = entity.getId();
        dto.invoiceNumber = entity.getInvoiceNumber();
        dto.estimateId = entity.getEstimateId();
        dto.customerName = entity.getCustomerName();
        dto.customerGstin = entity.getCustomerGstin();
        dto.taxMode = entity.getTaxMode();
        try {
            dto.lineItems = mapper.readValue(entity.getLineItemsJson(),
                    mapper.getTypeFactory().constructCollectionType(List.class, ManufacturingEstimateLineDTO.class));
        } catch (IOException exception) {
            throw new IllegalStateException("Stored invoice line items are invalid", exception);
        }
        dto.subtotal = entity.getSubtotal();
        dto.cgst = entity.getCgst();
        dto.sgst = entity.getSgst();
        dto.igst = entity.getIgst();
        dto.total = entity.getTotal();
        dto.status = entity.getStatus();
        dto.createdAt = entity.getCreatedAt();
        return dto;
    }

    public Long getId() { return id; }
    public String getInvoiceNumber() { return invoiceNumber; }
    public Long getEstimateId() { return estimateId; }
    public String getCustomerName() { return customerName; }
    public String getCustomerGstin() { return customerGstin; }
    public String getTaxMode() { return taxMode; }
    public List<ManufacturingEstimateLineDTO> getLineItems() { return lineItems; }
    public BigDecimal getSubtotal() { return subtotal; }
    public BigDecimal getCgst() { return cgst; }
    public BigDecimal getSgst() { return sgst; }
    public BigDecimal getIgst() { return igst; }
    public BigDecimal getTotal() { return total; }
    public String getStatus() { return status; }
    public LocalDateTime getCreatedAt() { return createdAt; }
}
