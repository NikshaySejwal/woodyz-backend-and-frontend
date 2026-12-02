package com.example.woodyzbackend.dto;

import java.math.BigDecimal;

import javax.validation.constraints.DecimalMin;
import javax.validation.constraints.NotBlank;
import javax.validation.constraints.NotNull;
import javax.validation.constraints.Size;

public class ManufacturingEstimateLineDTO {

    @NotBlank
    @Size(max = 200)
    private String description;

    @Size(max = 8)
    private String hsnSac;

    @NotNull
    @DecimalMin(value = "0.0001")
    private BigDecimal quantity;

    @NotNull
    @DecimalMin(value = "0.00")
    private BigDecimal rate;

    @NotNull
    @DecimalMin(value = "0.00")
    @javax.validation.constraints.DecimalMax(value = "100.00")
    private BigDecimal gstRate;

    public String getDescription() { return description; }
    public void setDescription(String description) { this.description = description; }
    public String getHsnSac() { return hsnSac; }
    public void setHsnSac(String hsnSac) { this.hsnSac = hsnSac; }
    public BigDecimal getQuantity() { return quantity; }
    public void setQuantity(BigDecimal quantity) { this.quantity = quantity; }
    public BigDecimal getRate() { return rate; }
    public void setRate(BigDecimal rate) { this.rate = rate; }
    public BigDecimal getGstRate() { return gstRate; }
    public void setGstRate(BigDecimal gstRate) { this.gstRate = gstRate; }
}
