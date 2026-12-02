package com.example.woodyzbackend.controller;

import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.stream.Collectors;

import org.springframework.data.domain.PageRequest;
import org.springframework.data.domain.Sort;
import org.springframework.http.ResponseEntity;
import org.springframework.security.access.prepost.PreAuthorize;
import org.springframework.security.core.Authentication;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

import com.example.woodyzbackend.dto.AdminSearchResultDTO;
import com.example.woodyzbackend.repository.ManufacturingEstimateRepository;
import com.example.woodyzbackend.repository.ManufacturingInvoiceRepository;
import com.example.woodyzbackend.repository.ManufacturingJobRepository;
import com.example.woodyzbackend.repository.ManufacturingQuoteRequestRepository;
import com.example.woodyzbackend.repository.OrderRepository;
import com.example.woodyzbackend.repository.ProductRepository;

@RestController
public class AdminSearchController {

    private final ProductRepository productRepository;
    private final OrderRepository orderRepository;
    private final ManufacturingQuoteRequestRepository quoteRepository;
    private final ManufacturingEstimateRepository estimateRepository;
    private final ManufacturingJobRepository jobRepository;
    private final ManufacturingInvoiceRepository invoiceRepository;

    public AdminSearchController(ProductRepository productRepository, OrderRepository orderRepository,
            ManufacturingQuoteRequestRepository quoteRepository, ManufacturingEstimateRepository estimateRepository,
            ManufacturingJobRepository jobRepository, ManufacturingInvoiceRepository invoiceRepository) {
        this.productRepository = productRepository;
        this.orderRepository = orderRepository;
        this.quoteRepository = quoteRepository;
        this.estimateRepository = estimateRepository;
        this.jobRepository = jobRepository;
        this.invoiceRepository = invoiceRepository;
    }

    @GetMapping("/api/admin/search")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','SALES','MANUFACTURING','FINANCE','INVENTORY','READ_ONLY')")
    public ResponseEntity<?> search(@RequestParam(required = false) String q, Authentication authentication) {
        String query = q == null ? "" : q.trim();
        if (query.length() < 2 || query.length() > 100) {
            return ResponseEntity.badRequest().body(java.util.Map.of("error", "Search query must be 2 to 100 characters"));
        }
        Set<String> roles = authentication.getAuthorities().stream()
                .map(authority -> authority.getAuthority().replace("ROLE_", ""))
                .collect(Collectors.toSet());
        boolean admin = roles.contains("ADMIN") || roles.contains("SUPER_ADMIN");
        var pageable = PageRequest.of(0, 5, Sort.by(Sort.Direction.DESC, "id"));
        List<AdminSearchResultDTO> results = new ArrayList<>();

        if (admin || roles.contains("INVENTORY") || roles.contains("READ_ONLY")) {
            productRepository.searchAdminProducts(query, pageable).forEach(product ->
                    results.add(new AdminSearchResultDTO("Product", product.getName(),
                            product.getCategory(), "/admin?product=" + product.getId())));
        }
        if (admin || roles.contains("SALES") || roles.contains("READ_ONLY")) {
            orderRepository.searchAdminOrders(query, pageable).forEach(order ->
                    results.add(new AdminSearchResultDTO("Order", "Order #" + order.getId(),
                            order.getStatus(), "/admin/sales?order=" + order.getId())));
            if (query.matches("[0-9]{1,18}")) {
                orderRepository.findById(Long.valueOf(query)).ifPresent(order ->
                        results.add(new AdminSearchResultDTO("Order", "Order #" + order.getId(),
                                order.getStatus(), "/admin/sales?order=" + order.getId())));
            }
        }
        if (admin || roles.contains("SALES") || roles.contains("MANUFACTURING") || roles.contains("READ_ONLY")) {
            quoteRepository.search(query, pageable).forEach(quote ->
                    results.add(new AdminSearchResultDTO("Quote", quote.getProductType(),
                            quote.getStatus() + " · " + quote.getName(), "/admin/manufacturing?tab=quotes")));
        }
        if (admin || roles.contains("MANUFACTURING") || roles.contains("FINANCE") || roles.contains("READ_ONLY")) {
            estimateRepository.search(query, pageable).forEach(estimate ->
                    results.add(new AdminSearchResultDTO("Estimate", estimate.getEstimateNumber(),
                            estimate.getCustomerName() + " · " + estimate.getStatus(), "/admin/manufacturing?tab=estimates")));
        }
        if (admin || roles.contains("MANUFACTURING") || roles.contains("INVENTORY") || roles.contains("READ_ONLY")) {
            jobRepository.search(query, pageable).forEach(job ->
                    results.add(new AdminSearchResultDTO("Job", job.getJobNumber(),
                            job.getStatus(), "/admin/manufacturing?tab=jobs")));
        }
        if (admin || roles.contains("FINANCE") || roles.contains("READ_ONLY")) {
            invoiceRepository.search(query, pageable).forEach(invoice ->
                    results.add(new AdminSearchResultDTO("Invoice", invoice.getInvoiceNumber(),
                            invoice.getCustomerName() + " · " + invoice.getStatus(), "/admin/invoices/" + invoice.getId())));
        }
        return ResponseEntity.ok(results.stream().limit(25).collect(Collectors.toList()));
    }
}
