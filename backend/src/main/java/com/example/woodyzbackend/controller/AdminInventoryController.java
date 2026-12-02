package com.example.woodyzbackend.controller;

import java.util.List;
import java.util.Map;

import javax.validation.Valid;

import org.springframework.http.HttpStatus;
import org.springframework.http.ResponseEntity;
import org.springframework.security.access.prepost.PreAuthorize;
import org.springframework.security.core.Authentication;
import org.springframework.web.bind.annotation.DeleteMapping;
import org.springframework.web.bind.annotation.ExceptionHandler;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.PutMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;
import org.springframework.web.bind.annotation.ResponseStatus;

import com.example.woodyzbackend.dto.InventoryItemRequestDTO;
import com.example.woodyzbackend.dto.PartyRequestDTO;
import com.example.woodyzbackend.dto.PartyResponseDTO;
import com.example.woodyzbackend.dto.PurchaseOrderReceiptDTO;
import com.example.woodyzbackend.dto.PurchaseOrderRequestDTO;
import com.example.woodyzbackend.dto.PurchaseOrderResponseDTO;
import com.example.woodyzbackend.dto.PurchaseOrderStatusDTO;
import com.example.woodyzbackend.dto.StockAdjustmentDTO;
import com.example.woodyzbackend.entity.InventoryItem;
import com.example.woodyzbackend.entity.Party;
import com.example.woodyzbackend.entity.StockMovement;
import com.example.woodyzbackend.service.InventoryOperationsService;

@RestController
@RequestMapping("/api/admin")
public class AdminInventoryController {
    private final InventoryOperationsService service;

    public AdminInventoryController(InventoryOperationsService service) {
        this.service = service;
    }

    @GetMapping("/inventory/items")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','INVENTORY','READ_ONLY')")
    public List<InventoryItem> items() { return service.items(); }

    @PostMapping("/inventory/items")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','INVENTORY')")
    public ResponseEntity<InventoryItem> createItem(@Valid @RequestBody InventoryItemRequestDTO request,
            Authentication authentication) {
        return ResponseEntity.status(HttpStatus.CREATED).body(service.createItem(request, authentication.getName()));
    }

    @PutMapping("/inventory/items/{id}")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','INVENTORY')")
    public InventoryItem updateItem(@PathVariable Long id, @Valid @RequestBody InventoryItemRequestDTO request) {
        return service.updateItem(id, request);
    }

    @PostMapping("/inventory/adjust")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','INVENTORY')")
    public InventoryItem adjustStock(@Valid @RequestBody StockAdjustmentDTO request, Authentication authentication) {
        return service.adjustStock(request.getInventoryItemId(), request.getQuantityDelta(), request.getReason(),
                authentication.getName());
    }

    @GetMapping("/inventory/movements")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','INVENTORY','READ_ONLY')")
    public List<StockMovement> movements(@RequestParam(required = false) Long itemId,
            @RequestParam(required = false) String type) {
        return service.movements(itemId, type);
    }

    @GetMapping("/inventory/summary")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','INVENTORY','READ_ONLY')")
    public Map<String, Long> inventorySummary() {
        return Map.of("lowStockItems", service.lowStockCount());
    }

    @GetMapping("/parties")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','SALES','FINANCE','INVENTORY','READ_ONLY')")
    public List<PartyResponseDTO> parties(@RequestParam(required = false) String type) {
        return service.parties(type);
    }

    @GetMapping("/parties/duplicate-check")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','SALES','FINANCE','INVENTORY')")
    public List<PartyResponseDTO> duplicateCandidates(@RequestParam(required = false) String phone,
            @RequestParam(required = false) String email, @RequestParam(required = false) Long excludeId) {
        return service.duplicateCandidates(phone, email, excludeId);
    }

    @PostMapping("/parties")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','SALES','FINANCE','INVENTORY')")
    public ResponseEntity<PartyResponseDTO> createParty(@Valid @RequestBody PartyRequestDTO request) {
        return ResponseEntity.status(HttpStatus.CREATED).body(service.saveParty(null, request));
    }

    @PutMapping("/parties/{id}")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','SALES','FINANCE','INVENTORY')")
    public PartyResponseDTO updateParty(@PathVariable Long id, @Valid @RequestBody PartyRequestDTO request) {
        return service.saveParty(id, request);
    }

    @DeleteMapping("/parties/{id}")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','SALES','FINANCE','INVENTORY')")
    public ResponseEntity<Void> deleteParty(@PathVariable Long id) {
        service.deleteParty(id);
        return ResponseEntity.noContent().build();
    }

    @GetMapping("/purchase-orders")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','INVENTORY','READ_ONLY')")
    public List<PurchaseOrderResponseDTO> purchaseOrders(@RequestParam(required = false) Long supplierId) {
        return service.purchaseOrders(supplierId);
    }

    @PostMapping("/purchase-orders")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','INVENTORY')")
    public ResponseEntity<PurchaseOrderResponseDTO> createPurchaseOrder(
            @Valid @RequestBody PurchaseOrderRequestDTO request) {
        return ResponseEntity.status(HttpStatus.CREATED).body(service.createPurchaseOrder(request));
    }

    @PutMapping("/purchase-orders/{id}/status")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','INVENTORY')")
    public PurchaseOrderResponseDTO updatePurchaseOrderStatus(@PathVariable Long id,
            @Valid @RequestBody PurchaseOrderStatusDTO request) {
        return service.updatePurchaseOrderStatus(id, request.getStatus());
    }

    @PostMapping("/purchase-orders/{id}/receive")
    @PreAuthorize("hasAnyRole('ADMIN','SUPER_ADMIN','INVENTORY')")
    public PurchaseOrderResponseDTO receivePurchaseOrder(@PathVariable Long id,
            @Valid @RequestBody PurchaseOrderReceiptDTO request, Authentication authentication) {
        return service.receivePurchaseOrder(id, request, authentication.getName());
    }

    @ExceptionHandler(IllegalArgumentException.class)
    public ResponseEntity<Map<String, String>> badRequest(IllegalArgumentException exception) {
        return ResponseEntity.badRequest().body(Map.of("error", exception.getMessage()));
    }
}
