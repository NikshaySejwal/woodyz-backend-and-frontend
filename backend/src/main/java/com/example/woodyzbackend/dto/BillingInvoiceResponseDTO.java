package com.example.woodyzbackend.dto;

import java.io.IOException;
import java.math.BigDecimal;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.util.List;
import java.util.Map;

import com.example.woodyzbackend.entity.ManufacturingInvoice;
import com.fasterxml.jackson.core.type.TypeReference;
import com.fasterxml.jackson.databind.ObjectMapper;

public class BillingInvoiceResponseDTO {
    private Long id;
    private String invoiceNumber;
    private String docType;
    private Long partyId;
    private String customerName;
    private String customerGstin;
    private String customerStateCode;
    private String billingAddress;
    private String shippingAddress;
    private Long orderId;
    private Long jobId;
    private LocalDate invoiceDate;
    private List<Map<String, Object>> lineItems;
    private BigDecimal subtotal;
    private BigDecimal discountTotal;
    private BigDecimal cgst;
    private BigDecimal sgst;
    private BigDecimal igst;
    private BigDecimal total;
    private BigDecimal amountPaid;
    private BigDecimal balanceDue;
    private String taxMode;
    private String status;
    private LocalDateTime createdAt;
    private String companyName;
    private String companyGstin;
    private String companyStateCode;
    private String companyBillingAddress;

    public static BillingInvoiceResponseDTO from(ManufacturingInvoice invoice, ObjectMapper mapper,
            String companyName, String companyGstin, String companyStateCode, String companyBillingAddress) {
        BillingInvoiceResponseDTO dto = new BillingInvoiceResponseDTO();
        dto.id = invoice.getId();
        dto.invoiceNumber = invoice.getInvoiceNumber();
        dto.docType = invoice.getDocType();
        dto.partyId = invoice.getPartyId();
        dto.customerName = invoice.getCustomerName();
        dto.customerGstin = invoice.getCustomerGstin();
        dto.customerStateCode = invoice.getCustomerStateCode();
        dto.billingAddress = invoice.getBillingAddress();
        dto.shippingAddress = invoice.getShippingAddress();
        dto.orderId = invoice.getOrderId();
        dto.jobId = invoice.getJobId();
        dto.invoiceDate = invoice.getInvoiceDate();
        try {
            dto.lineItems = mapper.readValue(invoice.getLineItemsJson(), new TypeReference<List<Map<String, Object>>>() {});
        } catch (IOException exception) {
            throw new IllegalStateException("Stored invoice line items are invalid", exception);
        }
        dto.subtotal = invoice.getSubtotal();
        dto.discountTotal = invoice.getDiscountTotal();
        dto.cgst = invoice.getCgst();
        dto.sgst = invoice.getSgst();
        dto.igst = invoice.getIgst();
        dto.total = invoice.getTotal();
        dto.amountPaid = invoice.getAmountPaid();
        dto.balanceDue = invoice.getBalanceDue();
        dto.taxMode = invoice.getTaxMode();
        dto.status = invoice.getStatus();
        dto.createdAt = invoice.getCreatedAt();
        dto.companyName = companyName;
        dto.companyGstin = companyGstin;
        dto.companyStateCode = companyStateCode;
        dto.companyBillingAddress = companyBillingAddress;
        return dto;
    }
    public Long getId() { return id; }
    public String getInvoiceNumber() { return invoiceNumber; }
    public String getDocType() { return docType; }
    public Long getPartyId() { return partyId; }
    public String getCustomerName() { return customerName; }
    public String getCustomerGstin() { return customerGstin; }
    public String getCustomerStateCode() { return customerStateCode; }
    public String getBillingAddress() { return billingAddress; }
    public String getShippingAddress() { return shippingAddress; }
    public Long getOrderId() { return orderId; }
    public Long getJobId() { return jobId; }
    public LocalDate getInvoiceDate() { return invoiceDate; }
    public List<Map<String, Object>> getLineItems() { return lineItems; }
    public BigDecimal getSubtotal() { return subtotal; }
    public BigDecimal getDiscountTotal() { return discountTotal; }
    public BigDecimal getCgst() { return cgst; }
    public BigDecimal getSgst() { return sgst; }
    public BigDecimal getIgst() { return igst; }
    public BigDecimal getTotal() { return total; }
    public BigDecimal getAmountPaid() { return amountPaid; }
    public BigDecimal getBalanceDue() { return balanceDue; }
    public String getTaxMode() { return taxMode; }
    public String getStatus() { return status; }
    public LocalDateTime getCreatedAt() { return createdAt; }
    public String getCompanyName() { return companyName; }
    public String getCompanyGstin() { return companyGstin; }
    public String getCompanyStateCode() { return companyStateCode; }
    public String getCompanyBillingAddress() { return companyBillingAddress; }
}
