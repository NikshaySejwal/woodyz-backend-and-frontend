package com.example.woodyzbackend.dto;

import java.time.LocalDate;
import java.util.List;

import javax.validation.Valid;
import javax.validation.constraints.NotEmpty;
import javax.validation.constraints.NotNull;

public class PurchaseOrderRequestDTO {
    @NotNull private Long supplierId;
    private LocalDate expectedDate;
    @NotEmpty private List<@Valid PurchaseOrderLineDTO> lines;

    public Long getSupplierId() { return supplierId; }
    public void setSupplierId(Long supplierId) { this.supplierId = supplierId; }
    public LocalDate getExpectedDate() { return expectedDate; }
    public void setExpectedDate(LocalDate expectedDate) { this.expectedDate = expectedDate; }
    public List<PurchaseOrderLineDTO> getLines() { return lines; }
    public void setLines(List<PurchaseOrderLineDTO> lines) { this.lines = lines; }
}
