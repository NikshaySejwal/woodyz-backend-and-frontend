package com.example.woodyzbackend.dto;

import java.time.LocalDateTime;

public class ManufacturingPageContentAdminDTO {

    private ManufacturingPageContentDTO content;
    private boolean published;
    private String updatedBy;
    private LocalDateTime updatedAt;

    public ManufacturingPageContentAdminDTO(ManufacturingPageContentDTO content, boolean published, String updatedBy,
            LocalDateTime updatedAt) {
        this.content = content;
        this.published = published;
        this.updatedBy = updatedBy;
        this.updatedAt = updatedAt;
    }

    public ManufacturingPageContentDTO getContent() {
        return content;
    }

    public boolean isPublished() {
        return published;
    }

    public String getUpdatedBy() {
        return updatedBy;
    }

    public LocalDateTime getUpdatedAt() {
        return updatedAt;
    }
}
