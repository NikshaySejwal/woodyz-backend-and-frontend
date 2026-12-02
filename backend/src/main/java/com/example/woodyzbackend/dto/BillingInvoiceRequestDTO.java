package com.example.woodyzbackend.dto;

import java.time.LocalDate;
import java.util.List;

import javax.validation.Valid;
import javax.validation.constraints.NotEmpty;
import javax.validation.constraints.NotNull;

public class BillingInvoiceRequestDTO {
    @NotNull private Long partyId;
    private Long orderId;
    private Long jobId;
    private LocalDate invoiceDate;
    @NotEmpty private List<@Valid BillingLineDTO> lines;

    public Long getPartyId() { return partyId; }
    public void setPartyId(Long partyId) { this.partyId = partyId; }
    public Long getOrderId() { return orderId; }
    public void setOrderId(Long orderId) { this.orderId = orderId; }
    public Long getJobId() { return jobId; }
    public void setJobId(Long jobId) { this.jobId = jobId; }
    public LocalDate getInvoiceDate() { return invoiceDate; }
    public void setInvoiceDate(LocalDate invoiceDate) { this.invoiceDate = invoiceDate; }
    public List<BillingLineDTO> getLines() { return lines; }
    public void setLines(List<BillingLineDTO> lines) { this.lines = lines; }
}
