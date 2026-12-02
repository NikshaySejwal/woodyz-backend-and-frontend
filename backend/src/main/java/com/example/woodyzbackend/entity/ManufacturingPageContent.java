package com.example.woodyzbackend.entity;

import java.time.LocalDateTime;

import javax.persistence.Column;
import javax.persistence.Entity;
import javax.persistence.Id;
import javax.persistence.Lob;
import javax.persistence.Table;

@Entity
@Table(name = "manufacturing_page_content")
public class ManufacturingPageContent {

    @Id
    private Integer id = 1;

    @Lob
    @Column(columnDefinition = "TEXT")
    private String draftJson;

    @Lob
    @Column(columnDefinition = "TEXT")
    private String publishedJson;

    private String updatedBy;
    private LocalDateTime updatedAt = LocalDateTime.now();

    public Integer getId() {
        return id;
    }

    public void setId(Integer id) {
        this.id = id;
    }

    public String getDraftJson() {
        return draftJson;
    }

    public void setDraftJson(String draftJson) {
        this.draftJson = draftJson;
    }

    public String getPublishedJson() {
        return publishedJson;
    }

    public void setPublishedJson(String publishedJson) {
        this.publishedJson = publishedJson;
    }

    public String getUpdatedBy() {
        return updatedBy;
    }

    public void setUpdatedBy(String updatedBy) {
        this.updatedBy = updatedBy;
    }

    public LocalDateTime getUpdatedAt() {
        return updatedAt;
    }

    public void setUpdatedAt(LocalDateTime updatedAt) {
        this.updatedAt = updatedAt;
    }
}
