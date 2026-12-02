package com.example.woodyzbackend.controller;

import java.util.List;
import java.util.stream.Collectors;

import javax.validation.Valid;

import org.springframework.http.ResponseEntity;
import org.springframework.security.access.prepost.PreAuthorize;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.PutMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;

import com.example.woodyzbackend.dto.ManufacturingEstimateCreateDTO;
import com.example.woodyzbackend.dto.ManufacturingEstimateResponseDTO;
import com.example.woodyzbackend.dto.ManufacturingEstimateStatusDTO;
import com.example.woodyzbackend.dto.ManufacturingInvoiceResponseDTO;
import com.example.woodyzbackend.dto.ManufacturingJobUpdateDTO;
import com.example.woodyzbackend.entity.ManufacturingInvoice;
import com.example.woodyzbackend.service.ManufacturingOperationsService;
import com.fasterxml.jackson.databind.ObjectMapper;

@RestController
@RequestMapping("/api/admin/manufacturing")
public class AdminManufacturingOperationsController {

    private final ManufacturingOperationsService service;
    private final ObjectMapper objectMapper;

    public AdminManufacturingOperationsController(ManufacturingOperationsService service, ObjectMapper objectMapper) {
        this.service = service;
        this.objectMapper = objectMapper;
    }

    @GetMapping("/estimates")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','MANUFACTURING','FINANCE','READ_ONLY')")
    public List<ManufacturingEstimateResponseDTO> estimates() {
        return service.estimates().stream()
                .map(estimate -> ManufacturingEstimateResponseDTO.from(estimate, objectMapper))
                .collect(Collectors.toList());
    }

    @PostMapping("/estimates")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','MANUFACTURING')")
    public ResponseEntity<?> createEstimate(@Valid @RequestBody ManufacturingEstimateCreateDTO request) {
        try {
            return ResponseEntity.status(201).body(ManufacturingEstimateResponseDTO.from(
                    service.createEstimate(request), objectMapper));
        } catch (IllegalArgumentException exception) {
            return ResponseEntity.badRequest().body(java.util.Map.of("error", exception.getMessage()));
        }
    }

    @PutMapping("/estimates/{id}")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','MANUFACTURING')")
    public ResponseEntity<?> updateEstimate(@PathVariable Long id,
            @Valid @RequestBody ManufacturingEstimateCreateDTO request) {
        try {
            return ResponseEntity.ok(ManufacturingEstimateResponseDTO.from(
                    service.updateEstimate(id, request), objectMapper));
        } catch (IllegalArgumentException exception) {
            return ResponseEntity.badRequest().body(java.util.Map.of("error", exception.getMessage()));
        }
    }

    @PutMapping("/estimates/{id}/status")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','MANUFACTURING')")
    public ResponseEntity<?> updateEstimateStatus(@PathVariable Long id,
            @Valid @RequestBody ManufacturingEstimateStatusDTO request) {
        try {
            return ResponseEntity.ok(ManufacturingEstimateResponseDTO.from(
                    service.updateEstimateStatus(id, request.getStatus()), objectMapper));
        } catch (IllegalArgumentException exception) {
            return ResponseEntity.badRequest().body(java.util.Map.of("error", exception.getMessage()));
        }
    }

    @PostMapping("/estimates/{id}/convert-to-job")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','MANUFACTURING')")
    public ResponseEntity<?> convertEstimateToJob(@PathVariable Long id) {
        try {
            return ResponseEntity.status(201).body(service.convertToJob(id));
        } catch (IllegalArgumentException exception) {
            return ResponseEntity.badRequest().body(java.util.Map.of("error", exception.getMessage()));
        }
    }

    @PostMapping("/estimates/{id}/convert-to-invoice")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','FINANCE')")
    public ResponseEntity<?> convertEstimateToInvoice(@PathVariable Long id) {
        try {
            return ResponseEntity.status(201).body(ManufacturingInvoiceResponseDTO.from(
                    service.convertToInvoice(id), objectMapper));
        } catch (IllegalArgumentException exception) {
            return ResponseEntity.badRequest().body(java.util.Map.of("error", exception.getMessage()));
        }
    }

    @GetMapping("/jobs")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','MANUFACTURING','INVENTORY','READ_ONLY')")
    public Object jobs() {
        return service.jobs();
    }

    @PutMapping("/jobs/{id}")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','MANUFACTURING','INVENTORY')")
    public ResponseEntity<?> updateJob(@PathVariable Long id, @Valid @RequestBody ManufacturingJobUpdateDTO update) {
        try {
            return ResponseEntity.ok(service.updateJob(id, update));
        } catch (IllegalArgumentException exception) {
            return ResponseEntity.badRequest().body(java.util.Map.of("error", exception.getMessage()));
        }
    }

    @GetMapping("/invoices")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','FINANCE','READ_ONLY')")
    public List<ManufacturingInvoiceResponseDTO> invoices() {
        return service.invoices().stream()
                .map(invoice -> ManufacturingInvoiceResponseDTO.from(invoice, objectMapper))
                .collect(Collectors.toList());
    }

    @GetMapping("/invoices/{id}")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','FINANCE','READ_ONLY')")
    public ResponseEntity<ManufacturingInvoiceResponseDTO> invoice(@PathVariable Long id) {
        ManufacturingInvoice invoice = service.invoice(id);
        return invoice == null ? ResponseEntity.notFound().build()
                : ResponseEntity.ok(ManufacturingInvoiceResponseDTO.from(invoice, objectMapper));
    }
}
