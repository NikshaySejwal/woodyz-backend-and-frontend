package com.example.woodyzbackend.dto;

import java.time.LocalDate;
import java.util.List;

import javax.validation.Valid;
import javax.validation.constraints.NotBlank;
import javax.validation.constraints.NotEmpty;
import javax.validation.constraints.NotNull;
import javax.validation.constraints.Size;

public class ManufacturingEstimateCreateDTO {

    @NotNull
    private Long quoteId;

    @NotBlank
    @Size(max = 160)
    private String customerName;

    @Size(max = 15)
    private String customerGstin;

    private LocalDate expiryDate;

    @NotBlank
    private String taxMode;

    @NotEmpty
    @Size(max = 50)
    private List<@Valid ManufacturingEstimateLineDTO> lineItems;

    public Long getQuoteId() { return quoteId; }
    public void setQuoteId(Long quoteId) { this.quoteId = quoteId; }
    public String getCustomerName() { return customerName; }
    public void setCustomerName(String customerName) { this.customerName = customerName; }
    public String getCustomerGstin() { return customerGstin; }
    public void setCustomerGstin(String customerGstin) { this.customerGstin = customerGstin; }
    public LocalDate getExpiryDate() { return expiryDate; }
    public void setExpiryDate(LocalDate expiryDate) { this.expiryDate = expiryDate; }
    public String getTaxMode() { return taxMode; }
    public void setTaxMode(String taxMode) { this.taxMode = taxMode; }
    public List<ManufacturingEstimateLineDTO> getLineItems() { return lineItems; }
    public void setLineItems(List<ManufacturingEstimateLineDTO> lineItems) { this.lineItems = lineItems; }
}
