package com.example.woodyzbackend.controller;

import java.util.List;

import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;

import com.example.woodyzbackend.dto.ManufacturingCatalogItemDTO;
import com.example.woodyzbackend.service.ManufacturingCatalogService;

@RestController
@RequestMapping("/api/public/manufacturing-catalog")
public class PublicManufacturingCatalogController {

    private final ManufacturingCatalogService service;

    public PublicManufacturingCatalogController(ManufacturingCatalogService service) {
        this.service = service;
    }

    @GetMapping
    public List<ManufacturingCatalogItemDTO> getPublishedItems() {
        return service.getPublishedItems();
    }
}
