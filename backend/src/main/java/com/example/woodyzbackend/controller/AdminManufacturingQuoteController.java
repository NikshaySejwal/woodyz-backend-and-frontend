package com.example.woodyzbackend.controller;

import java.util.List;
import java.util.stream.Collectors;

import javax.validation.Valid;

import org.springframework.http.ResponseEntity;
import org.springframework.security.access.prepost.PreAuthorize;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.PutMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;

import com.example.woodyzbackend.dto.ManufacturingQuoteAdminUpdateDTO;
import com.example.woodyzbackend.dto.ManufacturingQuoteRequestCreateDTO;
import com.example.woodyzbackend.dto.ManufacturingQuoteResponseDTO;
import com.example.woodyzbackend.service.ManufacturingQuoteRequestService;

@RestController
@RequestMapping("/api/admin/manufacturing/quotes")
public class AdminManufacturingQuoteController {

    private final ManufacturingQuoteRequestService service;

    public AdminManufacturingQuoteController(ManufacturingQuoteRequestService service) {
        this.service = service;
    }

    @GetMapping
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','MANUFACTURING','SALES','READ_ONLY')")
    public List<ManufacturingQuoteResponseDTO> getQuotes() {
        return service.findLatest().stream().map(ManufacturingQuoteResponseDTO::fromEntity)
                .collect(Collectors.toList());
    }

    @org.springframework.web.bind.annotation.PostMapping
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','MANUFACTURING','SALES')")
    public ResponseEntity<ManufacturingQuoteResponseDTO> createQuote(
            @Valid @RequestBody ManufacturingQuoteRequestCreateDTO request) {
        return ResponseEntity.status(201)
                .body(ManufacturingQuoteResponseDTO.fromEntity(service.create(request)));
    }

    @PutMapping("/{id}")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','MANUFACTURING','SALES')")
    public ResponseEntity<ManufacturingQuoteResponseDTO> updateQuote(@PathVariable Long id,
            @Valid @RequestBody ManufacturingQuoteAdminUpdateDTO update) {
        try {
            com.example.woodyzbackend.entity.ManufacturingQuoteRequest quote = service.updateAdmin(id, update);
            return quote == null
                    ? ResponseEntity.notFound().build()
                    : ResponseEntity.ok(ManufacturingQuoteResponseDTO.fromEntity(quote));
        } catch (IllegalArgumentException exception) {
            return ResponseEntity.badRequest().build();
        }
    }
}
