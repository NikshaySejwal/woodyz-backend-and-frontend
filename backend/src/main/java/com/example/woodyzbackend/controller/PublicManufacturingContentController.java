package com.example.woodyzbackend.controller;

import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;

import com.example.woodyzbackend.dto.ManufacturingPageContentDTO;
import com.example.woodyzbackend.service.ManufacturingPageContentService;

@RestController
@RequestMapping("/api/public/manufacturing-content")
public class PublicManufacturingContentController {

    private final ManufacturingPageContentService service;

    public PublicManufacturingContentController(ManufacturingPageContentService service) {
        this.service = service;
    }

    @GetMapping
    public ManufacturingPageContentDTO getContent() {
        return service.getPublicContent();
    }
}
