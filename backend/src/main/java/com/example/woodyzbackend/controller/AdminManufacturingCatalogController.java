package com.example.woodyzbackend.controller;

import java.util.List;

import javax.validation.Valid;

import org.springframework.http.HttpStatus;
import org.springframework.http.ResponseEntity;
import org.springframework.security.access.prepost.PreAuthorize;
import org.springframework.web.bind.annotation.DeleteMapping;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.PutMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;

import com.example.woodyzbackend.dto.ManufacturingCatalogItemDTO;
import com.example.woodyzbackend.service.ManufacturingCatalogService;

@RestController
@RequestMapping("/api/admin/manufacturing/catalog")
public class AdminManufacturingCatalogController {

    private final ManufacturingCatalogService service;

    public AdminManufacturingCatalogController(ManufacturingCatalogService service) {
        this.service = service;
    }

    @GetMapping
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','MANUFACTURING','READ_ONLY')")
    public List<ManufacturingCatalogItemDTO> getItems() {
        return service.getAdminItems();
    }

    @PostMapping
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','MANUFACTURING')")
    public ResponseEntity<?> create(@Valid @RequestBody ManufacturingCatalogItemDTO request) {
        try {
            return ResponseEntity.status(HttpStatus.CREATED).body(service.create(request));
        } catch (IllegalArgumentException exception) {
            return ResponseEntity.badRequest().body(java.util.Map.of("error", exception.getMessage()));
        }
    }

    @PutMapping("/{id}")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','MANUFACTURING')")
    public ResponseEntity<?> update(@PathVariable Long id,
            @Valid @RequestBody ManufacturingCatalogItemDTO request) {
        try {
            ManufacturingCatalogItemDTO updated = service.update(id, request);
            return updated == null ? ResponseEntity.notFound().build() : ResponseEntity.ok(updated);
        } catch (IllegalArgumentException exception) {
            return ResponseEntity.badRequest().body(java.util.Map.of("error", exception.getMessage()));
        }
    }

    @DeleteMapping("/{id}")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','MANUFACTURING')")
    public ResponseEntity<Void> delete(@PathVariable Long id) {
        return service.delete(id) ? ResponseEntity.noContent().build() : ResponseEntity.notFound().build();
    }
}
