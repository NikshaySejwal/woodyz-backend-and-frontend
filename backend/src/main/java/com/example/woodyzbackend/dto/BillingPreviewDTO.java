package com.example.woodyzbackend.dto;

import java.math.BigDecimal;
import java.util.List;

public class BillingPreviewDTO {
    private String taxMode;
    private List<BillingLineDTO> lines;
    private BigDecimal subtotal;
    private BigDecimal discountTotal;
    private BigDecimal cgst;
    private BigDecimal sgst;
    private BigDecimal igst;
    private BigDecimal grandTotal;

    public BillingPreviewDTO(String taxMode, List<BillingLineDTO> lines, BigDecimal subtotal,
            BigDecimal discountTotal, BigDecimal cgst, BigDecimal sgst, BigDecimal igst, BigDecimal grandTotal) {
        this.taxMode = taxMode;
        this.lines = lines;
        this.subtotal = subtotal;
        this.discountTotal = discountTotal;
        this.cgst = cgst;
        this.sgst = sgst;
        this.igst = igst;
        this.grandTotal = grandTotal;
    }
    public String getTaxMode() { return taxMode; }
    public List<BillingLineDTO> getLines() { return lines; }
    public BigDecimal getSubtotal() { return subtotal; }
    public BigDecimal getDiscountTotal() { return discountTotal; }
    public BigDecimal getCgst() { return cgst; }
    public BigDecimal getSgst() { return sgst; }
    public BigDecimal getIgst() { return igst; }
    public BigDecimal getGrandTotal() { return grandTotal; }
}
