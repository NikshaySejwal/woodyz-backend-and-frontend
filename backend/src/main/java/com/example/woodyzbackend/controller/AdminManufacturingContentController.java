package com.example.woodyzbackend.controller;

import javax.validation.Valid;

import org.springframework.security.core.Authentication;
import org.springframework.security.access.prepost.PreAuthorize;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PutMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;

import com.example.woodyzbackend.dto.ManufacturingPageContentAdminDTO;
import com.example.woodyzbackend.dto.ManufacturingPageContentUpdateDTO;
import com.example.woodyzbackend.service.ManufacturingPageContentService;

@RestController
@RequestMapping("/api/admin/manufacturing-content")
public class AdminManufacturingContentController {

    private final ManufacturingPageContentService service;

    public AdminManufacturingContentController(ManufacturingPageContentService service) {
        this.service = service;
    }

    @GetMapping
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','MANUFACTURING','READ_ONLY')")
    public ManufacturingPageContentAdminDTO getContent() {
        return service.getAdminContent();
    }

    @PutMapping
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','MANUFACTURING')")
    public ManufacturingPageContentAdminDTO updateContent(@Valid @RequestBody ManufacturingPageContentUpdateDTO update,
            Authentication authentication) {
        return service.save(update, authentication.getName());
    }
}
