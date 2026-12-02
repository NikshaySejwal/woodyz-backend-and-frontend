package com.example.woodyzbackend.dto;

import javax.validation.Valid;
import javax.validation.constraints.NotNull;

public class ManufacturingPageContentUpdateDTO {

    @Valid
    @NotNull
    private ManufacturingPageContentDTO content;
    private boolean publish;

    public ManufacturingPageContentDTO getContent() {
        return content;
    }

    public void setContent(ManufacturingPageContentDTO content) {
        this.content = content;
    }

    public boolean isPublish() {
        return publish;
    }

    public void setPublish(boolean publish) {
        this.publish = publish;
    }
}
