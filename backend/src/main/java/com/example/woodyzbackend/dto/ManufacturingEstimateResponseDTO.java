package com.example.woodyzbackend.dto;

import java.io.IOException;
import java.math.BigDecimal;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.util.List;

import com.example.woodyzbackend.entity.ManufacturingEstimate;
import com.fasterxml.jackson.databind.ObjectMapper;

public class ManufacturingEstimateResponseDTO {

    private Long id;
    private String estimateNumber;
    private Long quoteId;
    private String customerName;
    private String customerGstin;
    private LocalDate expiryDate;
    private String taxMode;
    private List<ManufacturingEstimateLineDTO> lineItems;
    private BigDecimal subtotal;
    private BigDecimal cgst;
    private BigDecimal sgst;
    private BigDecimal igst;
    private BigDecimal total;
    private String status;
    private LocalDateTime createdAt;

    public static ManufacturingEstimateResponseDTO from(ManufacturingEstimate entity, ObjectMapper mapper) {
        ManufacturingEstimateResponseDTO dto = new ManufacturingEstimateResponseDTO();
        dto.id = entity.getId();
        dto.estimateNumber = entity.getEstimateNumber();
        dto.quoteId = entity.getQuoteId();
        dto.customerName = entity.getCustomerName();
        dto.customerGstin = entity.getCustomerGstin();
        dto.expiryDate = entity.getExpiryDate();
        dto.taxMode = entity.getTaxMode();
        try {
            dto.lineItems = mapper.readValue(entity.getLineItemsJson(),
                    mapper.getTypeFactory().constructCollectionType(List.class, ManufacturingEstimateLineDTO.class));
        } catch (IOException exception) {
            throw new IllegalStateException("Stored estimate line items are invalid", exception);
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
    public String getEstimateNumber() { return estimateNumber; }
    public Long getQuoteId() { return quoteId; }
    public String getCustomerName() { return customerName; }
    public String getCustomerGstin() { return customerGstin; }
    public LocalDate getExpiryDate() { return expiryDate; }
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
