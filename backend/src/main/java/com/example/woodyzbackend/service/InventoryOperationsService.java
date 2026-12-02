package com.example.woodyzbackend.service;

import java.math.BigDecimal;
import java.math.RoundingMode;
import java.time.LocalDate;
import java.time.ZoneId;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.stream.Collectors;

import org.springframework.data.domain.PageRequest;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

import com.example.woodyzbackend.dto.InventoryItemRequestDTO;
import com.example.woodyzbackend.dto.PartyRequestDTO;
import com.example.woodyzbackend.dto.PartyResponseDTO;
import com.example.woodyzbackend.dto.PurchaseOrderLineDTO;
import com.example.woodyzbackend.dto.PurchaseOrderReceiptDTO;
import com.example.woodyzbackend.dto.PurchaseOrderRequestDTO;
import com.example.woodyzbackend.dto.PurchaseOrderResponseDTO;
import com.example.woodyzbackend.entity.InventoryItem;
import com.example.woodyzbackend.entity.Party;
import com.example.woodyzbackend.entity.PurchaseOrder;
import com.example.woodyzbackend.entity.PurchaseOrderLine;
import com.example.woodyzbackend.entity.StockMovement;
import com.example.woodyzbackend.repository.InventoryItemRepository;
import com.example.woodyzbackend.repository.ManufacturingInvoiceRepository;
import com.example.woodyzbackend.repository.ExpenseRepository;
import com.example.woodyzbackend.repository.PartyRepository;
import com.example.woodyzbackend.repository.ProductRepository;
import com.example.woodyzbackend.repository.PurchaseOrderLineRepository;
import com.example.woodyzbackend.repository.PurchaseOrderRepository;
import com.example.woodyzbackend.repository.StockMovementRepository;

@Service
public class InventoryOperationsService {
    private static final BigDecimal ZERO = new BigDecimal("0.00");
    private static final Set<String> ITEM_TYPES = Set.of("FINISHED_GOOD", "RAW_MATERIAL");
    private static final Set<String> UNITS = Set.of("pcs", "sqft", "kg", "sheet");
    private static final Set<BigDecimal> TAX_RATES = Set.of(new BigDecimal("0"), new BigDecimal("5"),
            new BigDecimal("12"), new BigDecimal("18"), new BigDecimal("28"));
    private final InventoryItemRepository itemRepository;
    private final StockMovementRepository movementRepository;
    private final PartyRepository partyRepository;
    private final PurchaseOrderRepository purchaseOrderRepository;
    private final PurchaseOrderLineRepository purchaseOrderLineRepository;
    private final ManufacturingInvoiceRepository invoiceRepository;
    private final ProductRepository productRepository;
    private final ExpenseRepository expenseRepository;

    public InventoryOperationsService(InventoryItemRepository itemRepository,
            StockMovementRepository movementRepository, PartyRepository partyRepository,
            PurchaseOrderRepository purchaseOrderRepository, PurchaseOrderLineRepository purchaseOrderLineRepository,
            ManufacturingInvoiceRepository invoiceRepository, ProductRepository productRepository,
            ExpenseRepository expenseRepository) {
        this.itemRepository = itemRepository;
        this.movementRepository = movementRepository;
        this.partyRepository = partyRepository;
        this.purchaseOrderRepository = purchaseOrderRepository;
        this.purchaseOrderLineRepository = purchaseOrderLineRepository;
        this.invoiceRepository = invoiceRepository;
        this.productRepository = productRepository;
        this.expenseRepository = expenseRepository;
    }

    public List<InventoryItem> items() {
        return itemRepository.findAllByOrderByNameAsc();
    }

    @Transactional
    public InventoryItem createItem(InventoryItemRequestDTO request, String actor) {
        validateItem(request);
        if (itemRepository.existsBySkuIgnoreCase(request.getSku().trim())) {
            throw new IllegalArgumentException("SKU is already in use");
        }
        InventoryItem item = new InventoryItem();
        applyItem(item, request);
        item.setCurrentStock(request.getOpeningStock());
        item = itemRepository.save(item);
        if (item.getCurrentStock().signum() > 0) {
            movementRepository.save(new StockMovement(item.getId(), "OPENING", item.getCurrentStock(),
                    "Opening stock", "INVENTORY_ITEM", item.getId(), actor));
        }
        return item;
    }

    @Transactional
    public InventoryItem updateItem(Long id, InventoryItemRequestDTO request) {
        InventoryItem item = itemRepository.findByIdForUpdate(id)
                .orElseThrow(() -> new IllegalArgumentException("Inventory item not found"));
        validateItem(request);
        if (!item.getSku().equalsIgnoreCase(request.getSku().trim())
                && itemRepository.existsBySkuIgnoreCase(request.getSku().trim())) {
            throw new IllegalArgumentException("SKU is already in use");
        }
        if (item.getCurrentStock().compareTo(request.getOpeningStock()) != 0) {
            throw new IllegalArgumentException("Stock changes must use the adjustment endpoint");
        }
        applyItem(item, request);
        return itemRepository.save(item);
    }

    @Transactional
    public InventoryItem adjustStock(Long itemId, BigDecimal delta, String reason, String actor) {
        if (delta == null || delta.signum() == 0) {
            throw new IllegalArgumentException("Adjustment quantity must be non-zero");
        }
        String cleanReason = trimRequired(reason, "Adjustment reason is required");
        InventoryItem item = itemRepository.findByIdForUpdate(itemId)
                .orElseThrow(() -> new IllegalArgumentException("Inventory item not found"));
        BigDecimal updated = item.getCurrentStock().add(delta);
        if (updated.signum() < 0 || updated.compareTo(item.getReservedStock()) < 0) {
            throw new IllegalArgumentException("Adjustment cannot reduce stock below reserved quantity");
        }
        item.setCurrentStock(updated);
        item.setUpdatedAt(java.time.LocalDateTime.now());
        itemRepository.save(item);
        movementRepository.save(new StockMovement(itemId, "ADJUSTMENT", delta, cleanReason, null, null, actor));
        return item;
    }

    public List<StockMovement> movements(Long itemId, String movementType) {
        PageRequest page = PageRequest.of(0, 500);
        if (itemId != null) {
            return movementRepository.findAllByInventoryItemIdOrderByCreatedAtDesc(itemId, page);
        }
        if (movementType != null && !movementType.isBlank()) {
            return movementRepository.findAllByMovementTypeOrderByCreatedAtDesc(
                    movementType.trim().toUpperCase(Locale.ROOT), page);
        }
        return movementRepository.findAllByOrderByCreatedAtDesc(page);
    }

    public long lowStockCount() {
        return itemRepository.countLowStock();
    }

    public List<PartyResponseDTO> parties(String type) {
        List<Party> parties = type == null || type.isBlank()
                ? partyRepository.findAllByOrderByNameAsc()
                : partyRepository.findByPartyTypeInOrderByNameAsc(List.of(type.toUpperCase(Locale.ROOT), "BOTH"));
        return parties.stream().map(this::partyView).collect(Collectors.toList());
    }

    @Transactional
    public PartyResponseDTO saveParty(Long id, PartyRequestDTO request) {
        String type = request.getPartyType().trim().toUpperCase(Locale.ROOT);
        if (!Set.of("CUSTOMER", "SUPPLIER", "BOTH").contains(type)) {
            throw new IllegalArgumentException("Party type must be CUSTOMER, SUPPLIER, or BOTH");
        }
        String stateCode = trimNullable(request.getStateCode());
        if (stateCode != null && !stateCode.matches("[0-9]{2}")) {
            throw new IllegalArgumentException("State code must be a two-digit GST code");
        }
        Party party = id == null ? new Party() : partyRepository.findById(id)
                .orElseThrow(() -> new IllegalArgumentException("Party not found"));
        party.setPartyType(type);
        party.setName(trimRequired(request.getName(), "Party name is required"));
        party.setBusinessName(trimNullable(request.getBusinessName()));
        party.setPhone(trimNullable(request.getPhone()));
        party.setEmail(trimNullable(request.getEmail()));
        party.setNormalizedPhone(normalizePhone(request.getPhone()));
        party.setNormalizedEmail(normalizeEmail(request.getEmail()));
        party.setGstin(trimNullable(request.getGstin()));
        party.setBillingAddress(trimNullable(request.getBillingAddress()));
        party.setShippingAddress(trimNullable(request.getShippingAddress()));
        party.setStateCode(stateCode);
        party.setOpeningBalance(request.getOpeningBalance());
        party.setNotes(trimNullable(request.getNotes()));
        return partyView(partyRepository.save(party));
    }

    public List<PartyResponseDTO> duplicateCandidates(String phone, String email, Long excludeId) {
        List<Party> matches = new ArrayList<>();
        String normalizedPhone = normalizePhone(phone);
        String normalizedEmail = normalizeEmail(email);
        if (normalizedPhone != null) {
            partyRepository.findFirstByNormalizedPhone(normalizedPhone)
                    .filter(party -> !party.getId().equals(excludeId)).ifPresent(matches::add);
        }
        if (normalizedEmail != null) {
            partyRepository.findFirstByNormalizedEmail(normalizedEmail)
                    .filter(party -> !party.getId().equals(excludeId))
                    .filter(party -> matches.stream().noneMatch(existing -> existing.getId().equals(party.getId())))
                    .ifPresent(matches::add);
        }
        return matches.stream().map(this::partyView).collect(Collectors.toList());
    }

    @Transactional
    public void deleteParty(Long id) {
        if (!partyRepository.existsById(id)) {
            throw new IllegalArgumentException("Party not found");
        }
        if (purchaseOrderRepository.existsBySupplierId(id) || invoiceRepository.existsByPartyId(id)
                || expenseRepository.existsBySupplierId(id)) {
            throw new IllegalArgumentException("Party is linked to purchase or billing records and cannot be deleted");
        }
        partyRepository.deleteById(id);
    }

    public List<PurchaseOrderResponseDTO> purchaseOrders(Long supplierId) {
        List<PurchaseOrder> orders = supplierId == null ? purchaseOrderRepository.findAllByOrderByCreatedAtDesc()
                : purchaseOrderRepository.findAllBySupplierIdOrderByCreatedAtDesc(supplierId);
        return orders.stream().map(this::purchaseOrderView).collect(Collectors.toList());
    }

    @Transactional
    public PurchaseOrderResponseDTO createPurchaseOrder(PurchaseOrderRequestDTO request) {
        Party supplier = supplier(request.getSupplierId());
        PurchaseOrder po = new PurchaseOrder();
        po.setSupplierId(supplier.getId());
        po.setExpectedDate(request.getExpectedDate());
        BigDecimal subtotal = ZERO;
        BigDecimal taxes = ZERO;
        List<PurchaseOrderLine> lines = new ArrayList<>();
        for (PurchaseOrderLineDTO requestLine : request.getLines()) {
            InventoryItem item = itemRepository.findById(requestLine.getInventoryItemId())
                    .orElseThrow(() -> new IllegalArgumentException("Purchase order inventory item not found"));
            validateTaxRate(requestLine.getTaxRatePercent());
            if (requestLine.getQuantity().signum() <= 0 || requestLine.getUnitCost().signum() < 0) {
                throw new IllegalArgumentException("Purchase order quantity and unit cost are invalid");
            }
            BigDecimal lineSubtotal = money(requestLine.getQuantity().multiply(requestLine.getUnitCost()));
            BigDecimal lineTax = money(lineSubtotal.multiply(requestLine.getTaxRatePercent())
                    .divide(new BigDecimal("100"), 4, RoundingMode.HALF_UP));
            subtotal = subtotal.add(lineSubtotal);
            taxes = taxes.add(lineTax);
            PurchaseOrderLine line = new PurchaseOrderLine();
            line.setInventoryItemId(item.getId());
            line.setItemName(item.getName());
            line.setQuantity(requestLine.getQuantity());
            line.setUnitCost(requestLine.getUnitCost());
            line.setTaxRatePercent(requestLine.getTaxRatePercent());
            lines.add(line);
        }
        po.setSubtotal(money(subtotal));
        po.setTaxTotal(money(taxes));
        po.setGrandTotal(money(subtotal.add(taxes)));
        po = purchaseOrderRepository.save(po);
        po.setPoNumber(poNumber(po.getId()));
        po = purchaseOrderRepository.save(po);
        for (PurchaseOrderLine line : lines) {
            line.setPurchaseOrderId(po.getId());
            purchaseOrderLineRepository.save(line);
        }
        return purchaseOrderView(po);
    }

    @Transactional
    public PurchaseOrderResponseDTO updatePurchaseOrderStatus(Long id, String status) {
        PurchaseOrder po = purchaseOrderRepository.findByIdForUpdate(id)
                .orElseThrow(() -> new IllegalArgumentException("Purchase order not found"));
        String next = status == null ? "" : status.trim().toUpperCase(Locale.ROOT);
        boolean valid = "DRAFT".equals(po.getStatus()) && "SENT".equals(next)
                || Set.of("SENT", "PARTIALLY_RECEIVED").contains(po.getStatus()) && "CANCELLED".equals(next);
        if (!valid) {
            throw new IllegalArgumentException("Invalid purchase order status transition");
        }
        po.setStatus(next);
        return purchaseOrderView(purchaseOrderRepository.save(po));
    }

    @Transactional
    public PurchaseOrderResponseDTO receivePurchaseOrder(Long id, PurchaseOrderReceiptDTO request, String actor) {
        PurchaseOrder po = purchaseOrderRepository.findByIdForUpdate(id)
                .orElseThrow(() -> new IllegalArgumentException("Purchase order not found"));
        if (!Set.of("SENT", "PARTIALLY_RECEIVED").contains(po.getStatus())) {
            throw new IllegalArgumentException("Only sent or partially received purchase orders can be received");
        }
        List<PurchaseOrderLine> orderLines = purchaseOrderLineRepository.findAllByPurchaseOrderIdOrderByIdAsc(id);
        Map<Long, PurchaseOrderLine> linesById = orderLines.stream()
                .collect(Collectors.toMap(PurchaseOrderLine::getId, line -> line));
        Set<Long> receivedIds = new java.util.HashSet<>();
        for (PurchaseOrderReceiptDTO.LineReceipt receipt : request.getLines()) {
            if (!receivedIds.add(receipt.getLineId())) {
                throw new IllegalArgumentException("Each purchase order line can appear only once per receipt");
            }
            PurchaseOrderLine line = linesById.get(receipt.getLineId());
            if (line == null || receipt.getQuantity().signum() <= 0
                    || line.getReceivedQuantity().add(receipt.getQuantity()).compareTo(line.getQuantity()) > 0) {
                throw new IllegalArgumentException("Received quantity exceeds the outstanding purchase order quantity");
            }
            InventoryItem item = itemRepository.findByIdForUpdate(line.getInventoryItemId())
                    .orElseThrow(() -> new IllegalStateException("Purchase order inventory item no longer exists"));
            item.setCurrentStock(item.getCurrentStock().add(receipt.getQuantity()));
            item.setUpdatedAt(java.time.LocalDateTime.now());
            itemRepository.save(item);
            line.setReceivedQuantity(line.getReceivedQuantity().add(receipt.getQuantity()));
            purchaseOrderLineRepository.save(line);
            movementRepository.save(new StockMovement(item.getId(), "PURCHASE_RECEIPT", receipt.getQuantity(),
                    "Goods received against " + po.getPoNumber(), "PURCHASE_ORDER", po.getId(), actor));
        }
        boolean complete = orderLines.stream().allMatch(line -> line.getReceivedQuantity().compareTo(line.getQuantity()) == 0);
        po.setStatus(complete ? "RECEIVED" : "PARTIALLY_RECEIVED");
        return purchaseOrderView(purchaseOrderRepository.save(po));
    }

    public List<PurchaseOrderLine> purchaseOrderLines(Long id) {
        return purchaseOrderLineRepository.findAllByPurchaseOrderIdOrderByIdAsc(id);
    }

    private void validateItem(InventoryItemRequestDTO request) {
        String type = request.getItemType().trim().toUpperCase(Locale.ROOT);
        if (!ITEM_TYPES.contains(type) || !UNITS.contains(request.getUnit().trim().toLowerCase(Locale.ROOT))) {
            throw new IllegalArgumentException("Invalid inventory item type or unit");
        }
        if (request.getOpeningStock().signum() < 0 || request.getReorderLevel().signum() < 0
                || request.getUnitCost().signum() < 0) {
            throw new IllegalArgumentException("Stock, reorder level, and unit cost cannot be negative");
        }
        if (request.getProductId() != null && (!"FINISHED_GOOD".equals(type)
                || !productRepository.existsById(request.getProductId()))) {
            throw new IllegalArgumentException("Linked product must exist and be a finished good");
        }
    }

    private void applyItem(InventoryItem item, InventoryItemRequestDTO request) {
        item.setSku(request.getSku().trim());
        item.setName(request.getName().trim());
        item.setItemType(request.getItemType().trim().toUpperCase(Locale.ROOT));
        item.setCategory(request.getCategory().trim());
        item.setUnit(request.getUnit().trim().toLowerCase(Locale.ROOT));
        item.setReorderLevel(request.getReorderLevel());
        item.setUnitCost(request.getUnitCost());
        item.setProductId(request.getProductId());
        item.setUpdatedAt(java.time.LocalDateTime.now());
    }

    private Party supplier(Long id) {
        Party party = partyRepository.findById(id).orElseThrow(() -> new IllegalArgumentException("Supplier not found"));
        if (!Set.of("SUPPLIER", "BOTH").contains(party.getPartyType())) {
            throw new IllegalArgumentException("Purchase orders require a supplier party");
        }
        return party;
    }

    private PurchaseOrderResponseDTO purchaseOrderView(PurchaseOrder po) {
        Party supplier = partyRepository.findById(po.getSupplierId()).orElse(null);
        return PurchaseOrderResponseDTO.from(po, supplier == null ? "" : supplier.getName(),
                purchaseOrderLineRepository.findAllByPurchaseOrderIdOrderByIdAsc(po.getId()));
    }

    private PartyResponseDTO partyView(Party party) {
        PartyResponseDTO view = PartyResponseDTO.from(party);
        BigDecimal receivable = party.getOpeningBalance();
        for (com.example.woodyzbackend.entity.ManufacturingInvoice invoice : invoiceRepository.findAllByPartyId(party.getId())) {
            if (Set.of("ISSUED", "PARTIALLY_PAID").contains(invoice.getStatus()) && invoice.getBalanceDue() != null) {
                receivable = receivable.add(invoice.getBalanceDue());
            }
        }
        BigDecimal payable = party.getOpeningBalance();
        if (Set.of("SUPPLIER", "BOTH").contains(party.getPartyType())) {
            for (PurchaseOrder po : purchaseOrderRepository.findAllBySupplierIdOrderByCreatedAtDesc(party.getId())) {
                if (Set.of("SENT", "PARTIALLY_RECEIVED", "RECEIVED").contains(po.getStatus())) {
                    payable = payable.add(po.getGrandTotal());
                }
            }
        }
        view.setReceivableBalance(money(receivable));
        view.setPayableBalance(money(payable));
        return view;
    }

    private void validateTaxRate(BigDecimal rate) {
        if (rate == null || TAX_RATES.stream().noneMatch(allowed -> allowed.compareTo(rate) == 0)) {
            throw new IllegalArgumentException("GST rate must be 0, 5, 12, 18, or 28 percent");
        }
    }

    private String poNumber(Long id) {
        int year = LocalDate.now(ZoneId.of("Asia/Kolkata")).getYear();
        return String.format(Locale.ROOT, "PO-%d-%04d", year, id);
    }

    private BigDecimal money(BigDecimal value) {
        return value.setScale(2, RoundingMode.HALF_UP);
    }

    private String normalizePhone(String phone) {
        if (phone == null || phone.isBlank()) return null;
        String normalized = phone.replaceAll("[^0-9]", "");
        return normalized.isEmpty() ? null : normalized;
    }

    private String normalizeEmail(String email) {
        return email == null || email.isBlank() ? null : email.trim().toLowerCase(Locale.ROOT);
    }

    private String trimRequired(String value, String message) {
        if (value == null || value.trim().isEmpty()) throw new IllegalArgumentException(message);
        return value.trim();
    }

    private String trimNullable(String value) {
        return value == null || value.trim().isEmpty() ? null : value.trim();
    }
}
