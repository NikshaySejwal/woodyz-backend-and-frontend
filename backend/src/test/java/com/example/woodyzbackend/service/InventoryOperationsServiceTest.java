package com.example.woodyzbackend.service;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.mockito.ArgumentMatchers.any;
import static org.mockito.Mockito.verify;
import static org.mockito.Mockito.when;

import java.math.BigDecimal;
import java.util.List;
import java.util.Optional;

import org.junit.jupiter.api.Test;

import com.example.woodyzbackend.dto.PurchaseOrderReceiptDTO;
import com.example.woodyzbackend.entity.InventoryItem;
import com.example.woodyzbackend.entity.Party;
import com.example.woodyzbackend.entity.PurchaseOrder;
import com.example.woodyzbackend.entity.PurchaseOrderLine;
import com.example.woodyzbackend.entity.StockMovement;
import com.example.woodyzbackend.repository.InventoryItemRepository;
import com.example.woodyzbackend.repository.ManufacturingInvoiceRepository;
import com.example.woodyzbackend.repository.PartyRepository;
import com.example.woodyzbackend.repository.ProductRepository;
import com.example.woodyzbackend.repository.PurchaseOrderLineRepository;
import com.example.woodyzbackend.repository.PurchaseOrderRepository;
import com.example.woodyzbackend.repository.StockMovementRepository;

class InventoryOperationsServiceTest {
    @Test
    void purchaseReceiptUpdatesStockAndAppendsMovement() {
        InventoryItemRepository itemRepository = org.mockito.Mockito.mock(InventoryItemRepository.class);
        StockMovementRepository movementRepository = org.mockito.Mockito.mock(StockMovementRepository.class);
        PartyRepository partyRepository = org.mockito.Mockito.mock(PartyRepository.class);
        PurchaseOrderRepository orderRepository = org.mockito.Mockito.mock(PurchaseOrderRepository.class);
        PurchaseOrderLineRepository lineRepository = org.mockito.Mockito.mock(PurchaseOrderLineRepository.class);
        PurchaseOrder order = new PurchaseOrder();
        order.setId(7L);
        order.setSupplierId(3L);
        order.setPoNumber("PO-2026-0007");
        order.setStatus("SENT");
        PurchaseOrderLine line = new PurchaseOrderLine();
        line.setId(11L);
        line.setPurchaseOrderId(7L);
        line.setInventoryItemId(19L);
        line.setItemName("MDF sheet");
        line.setQuantity(new BigDecimal("5"));
        InventoryItem item = new InventoryItem();
        item.setId(19L);
        item.setCurrentStock(new BigDecimal("10"));
        item.setReservedStock(BigDecimal.ZERO);
        when(orderRepository.findByIdForUpdate(7L)).thenReturn(Optional.of(order));
        when(lineRepository.findAllByPurchaseOrderIdOrderByIdAsc(7L)).thenReturn(List.of(line));
        when(itemRepository.findByIdForUpdate(19L)).thenReturn(Optional.of(item));
        when(partyRepository.findById(3L)).thenReturn(Optional.of(new Party()));
        when(orderRepository.save(any(PurchaseOrder.class))).thenAnswer(invocation -> invocation.getArgument(0));
        when(itemRepository.save(any(InventoryItem.class))).thenAnswer(invocation -> invocation.getArgument(0));
        when(lineRepository.save(any(PurchaseOrderLine.class))).thenAnswer(invocation -> invocation.getArgument(0));
        when(movementRepository.save(any(StockMovement.class))).thenAnswer(invocation -> invocation.getArgument(0));

        InventoryOperationsService service = new InventoryOperationsService(itemRepository, movementRepository,
                partyRepository, orderRepository, lineRepository,
                org.mockito.Mockito.mock(ManufacturingInvoiceRepository.class),
                org.mockito.Mockito.mock(ProductRepository.class),
                org.mockito.Mockito.mock(com.example.woodyzbackend.repository.ExpenseRepository.class));
        PurchaseOrderReceiptDTO.LineReceipt receipt = new PurchaseOrderReceiptDTO.LineReceipt();
        receipt.setLineId(11L);
        receipt.setQuantity(new BigDecimal("2"));
        PurchaseOrderReceiptDTO request = new PurchaseOrderReceiptDTO();
        request.setLines(List.of(receipt));

        service.receivePurchaseOrder(7L, request, "inventory-user");

        assertEquals(new BigDecimal("12"), item.getCurrentStock());
        assertEquals("PARTIALLY_RECEIVED", order.getStatus());
        assertEquals(new BigDecimal("2"), line.getReceivedQuantity());
        org.mockito.ArgumentCaptor<StockMovement> movement = org.mockito.ArgumentCaptor.forClass(StockMovement.class);
        verify(movementRepository).save(movement.capture());
        assertEquals("PURCHASE_RECEIPT", movement.getValue().getMovementType());
        assertEquals(new BigDecimal("2"), movement.getValue().getQuantityDelta());
        assertEquals("inventory-user", movement.getValue().getActorUsername());
    }
}
