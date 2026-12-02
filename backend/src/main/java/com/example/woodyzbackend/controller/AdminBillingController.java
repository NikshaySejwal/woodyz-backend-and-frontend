package com.example.woodyzbackend.controller;

import java.util.List;
import java.util.Map;

import javax.validation.Valid;

import org.springframework.http.HttpStatus;
import org.springframework.http.ResponseEntity;
import org.springframework.security.access.prepost.PreAuthorize;
import org.springframework.security.core.Authentication;
import org.springframework.web.bind.annotation.ExceptionHandler;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.PutMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;

import com.example.woodyzbackend.dto.BillingInvoiceRequestDTO;
import com.example.woodyzbackend.dto.BillingInvoiceResponseDTO;
import com.example.woodyzbackend.dto.BillingPaymentRequestDTO;
import com.example.woodyzbackend.dto.BillingPreviewDTO;
import com.example.woodyzbackend.dto.BillingStatusDTO;
import com.example.woodyzbackend.dto.EstimateInvoiceConversionDTO;
import com.example.woodyzbackend.dto.ExpenseRequestDTO;
import com.example.woodyzbackend.exception.BillingConfigurationException;
import com.example.woodyzbackend.entity.BillingPayment;
import com.example.woodyzbackend.entity.Expense;
import com.example.woodyzbackend.service.BillingService;

@RestController
@RequestMapping("/api/admin/billing")
public class AdminBillingController {
    private final BillingService service;

    public AdminBillingController(BillingService service) {
        this.service = service;
    }

    @GetMapping("/summary")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','FINANCE','READ_ONLY')")
    public Map<String, Object> summary() { return service.summary(); }

    @GetMapping("/invoices")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','FINANCE','READ_ONLY')")
    public List<BillingInvoiceResponseDTO> invoices() { return service.invoices(); }

    @GetMapping("/invoices/{id}")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','FINANCE','READ_ONLY')")
    public BillingInvoiceResponseDTO invoice(@PathVariable Long id) { return service.invoice(id); }

    @PostMapping("/preview")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','FINANCE')")
    public BillingPreviewDTO preview(@Valid @RequestBody BillingInvoiceRequestDTO request) {
        return service.preview(request);
    }

    @PostMapping("/invoices")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','FINANCE')")
    public ResponseEntity<BillingInvoiceResponseDTO> createDraft(@Valid @RequestBody BillingInvoiceRequestDTO request) {
        return ResponseEntity.status(HttpStatus.CREATED).body(service.createDraft(request));
    }

    @PutMapping("/invoices/{id}")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','FINANCE')")
    public BillingInvoiceResponseDTO updateDraft(@PathVariable Long id,
            @Valid @RequestBody BillingInvoiceRequestDTO request) {
        return service.updateDraft(id, request);
    }

    @PostMapping("/estimates/{id}/convert-to-invoice")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','FINANCE')")
    public ResponseEntity<BillingInvoiceResponseDTO> convertEstimate(@PathVariable Long id,
            @Valid @RequestBody EstimateInvoiceConversionDTO request) {
        return ResponseEntity.status(HttpStatus.CREATED).body(service.convertEstimateToDraft(id, request));
    }

    @PostMapping("/invoices/{id}/issue")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','FINANCE')")
    public BillingInvoiceResponseDTO issue(@PathVariable Long id) { return service.issue(id); }

    @PutMapping("/invoices/{id}/status")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','FINANCE')")
    public BillingInvoiceResponseDTO updateStatus(@PathVariable Long id,
            @Valid @RequestBody BillingStatusDTO request) {
        return service.updateStatus(id, request.getStatus());
    }

    @PostMapping("/invoices/{id}/payments")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','FINANCE')")
    public ResponseEntity<BillingPayment> recordPayment(@PathVariable Long id,
            @Valid @RequestBody BillingPaymentRequestDTO request, Authentication authentication) {
        return ResponseEntity.status(HttpStatus.CREATED)
                .body(service.recordPayment(id, request, authentication.getName()));
    }

    @GetMapping("/payments")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','FINANCE','READ_ONLY')")
    public List<BillingPayment> payments() { return service.payments(); }

    @GetMapping("/invoices/{id}/payments")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','FINANCE','READ_ONLY')")
    public List<BillingPayment> paymentsForInvoice(@PathVariable Long id) {
        return service.paymentsForInvoice(id);
    }

    @GetMapping("/expenses")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','FINANCE','READ_ONLY')")
    public List<Expense> expenses() { return service.expenses(); }

    @PostMapping("/expenses")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','FINANCE')")
    public ResponseEntity<Expense> createExpense(@Valid @RequestBody ExpenseRequestDTO request,
            Authentication authentication) {
        return ResponseEntity.status(HttpStatus.CREATED)
                .body(service.createExpense(request, authentication.getName()));
    }

    @ExceptionHandler(IllegalArgumentException.class)
    public ResponseEntity<Map<String, String>> badRequest(IllegalArgumentException exception) {
        return ResponseEntity.badRequest().body(Map.of("error", exception.getMessage()));
    }

    @ExceptionHandler(BillingConfigurationException.class)
    public ResponseEntity<Map<String, String>> configurationError(BillingConfigurationException exception) {
        return ResponseEntity.status(HttpStatus.SERVICE_UNAVAILABLE)
                .body(Map.of("error", exception.getMessage()));
    }
}
