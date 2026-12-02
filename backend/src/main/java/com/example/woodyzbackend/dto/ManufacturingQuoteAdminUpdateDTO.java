package com.example.woodyzbackend.dto;

import java.time.LocalDate;

import javax.validation.constraints.NotBlank;
import javax.validation.constraints.Size;

public class ManufacturingQuoteAdminUpdateDTO {

    @NotBlank
    private String status;
    @Size(max = 80)
    private String assignedOwner;
    private LocalDate nextFollowUpDate;
    @Size(max = 5000)
    private String internalNotes;

    public String getStatus() {
        return status;
    }

    public void setStatus(String status) {
        this.status = status;
    }

    public String getAssignedOwner() {
        return assignedOwner;
    }

    public void setAssignedOwner(String assignedOwner) {
        this.assignedOwner = assignedOwner;
    }

    public LocalDate getNextFollowUpDate() {
        return nextFollowUpDate;
    }

    public void setNextFollowUpDate(LocalDate nextFollowUpDate) {
        this.nextFollowUpDate = nextFollowUpDate;
    }

    public String getInternalNotes() {
        return internalNotes;
    }

    public void setInternalNotes(String internalNotes) {
        this.internalNotes = internalNotes;
    }
}
