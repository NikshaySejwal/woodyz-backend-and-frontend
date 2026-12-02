package com.example.woodyzbackend.dto;

import java.math.BigDecimal;

import com.example.woodyzbackend.entity.Party;

public class PartyResponseDTO {
    private Long id;
    private String partyType;
    private String name;
    private String businessName;
    private String phone;
    private String email;
    private String gstin;
    private String billingAddress;
    private String shippingAddress;
    private String stateCode;
    private BigDecimal openingBalance;
    private BigDecimal receivableBalance;
    private BigDecimal payableBalance;
    private String notes;

    public static PartyResponseDTO from(Party party) {
        PartyResponseDTO dto = new PartyResponseDTO();
        dto.id = party.getId();
        dto.partyType = party.getPartyType();
        dto.name = party.getName();
        dto.businessName = party.getBusinessName();
        dto.phone = party.getPhone();
        dto.email = party.getEmail();
        dto.gstin = party.getGstin();
        dto.billingAddress = party.getBillingAddress();
        dto.shippingAddress = party.getShippingAddress();
        dto.stateCode = party.getStateCode();
        dto.openingBalance = party.getOpeningBalance();
        dto.receivableBalance = party.getOpeningBalance();
        dto.payableBalance = party.getOpeningBalance();
        dto.notes = party.getNotes();
        return dto;
    }

    public Long getId() { return id; }
    public String getPartyType() { return partyType; }
    public String getName() { return name; }
    public String getBusinessName() { return businessName; }
    public String getPhone() { return phone; }
    public String getEmail() { return email; }
    public String getGstin() { return gstin; }
    public String getBillingAddress() { return billingAddress; }
    public String getShippingAddress() { return shippingAddress; }
    public String getStateCode() { return stateCode; }
    public BigDecimal getOpeningBalance() { return openingBalance; }
    public BigDecimal getReceivableBalance() { return receivableBalance; }
    public void setReceivableBalance(BigDecimal receivableBalance) { this.receivableBalance = receivableBalance; }
    public BigDecimal getPayableBalance() { return payableBalance; }
    public void setPayableBalance(BigDecimal payableBalance) { this.payableBalance = payableBalance; }
    public String getNotes() { return notes; }
}
