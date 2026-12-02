package com.example.woodyzbackend.dto;

public class AdminSearchResultDTO {

    private final String type;
    private final String title;
    private final String detail;
    private final String href;

    public AdminSearchResultDTO(String type, String title, String detail, String href) {
        this.type = type;
        this.title = title;
        this.detail = detail;
        this.href = href;
    }

    public String getType() { return type; }
    public String getTitle() { return title; }
    public String getDetail() { return detail; }
    public String getHref() { return href; }
}
