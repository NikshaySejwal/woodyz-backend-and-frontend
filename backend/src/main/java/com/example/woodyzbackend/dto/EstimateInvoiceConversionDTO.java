package com.example.woodyzbackend.dto;

import javax.validation.constraints.NotNull;

public class EstimateInvoiceConversionDTO {
    @NotNull private Long partyId;
    public Long getPartyId() { return partyId; }
    public void setPartyId(Long partyId) { this.partyId = partyId; }
}
