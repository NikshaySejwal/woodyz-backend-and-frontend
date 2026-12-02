package com.example.woodyzbackend.service;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.mockito.ArgumentMatchers.any;
import static org.mockito.Mockito.verify;
import static org.mockito.Mockito.when;

import java.math.BigDecimal;
import java.time.LocalDate;
import java.util.List;
import java.util.Optional;

import org.junit.jupiter.api.Test;

import com.example.woodyzbackend.dto.BillingInvoiceRequestDTO;
import com.example.woodyzbackend.dto.BillingLineDTO;
import com.example.woodyzbackend.dto.BillingPaymentRequestDTO;
import com.example.woodyzbackend.dto.EstimateInvoiceConversionDTO;
import com.example.woodyzbackend.dto.ManufacturingEstimateLineDTO;
import com.example.woodyzbackend.entity.BillingPayment;
import com.example.woodyzbackend.entity.ManufacturingEstimate;
import com.example.woodyzbackend.entity.ManufacturingInvoice;
import com.example.woodyzbackend.entity.Party;
import com.example.woodyzbackend.repository.BillingPaymentRepository;
import com.example.woodyzbackend.repository.ExpenseRepository;
import com.example.woodyzbackend.repository.ManufacturingEstimateRepository;
import com.example.woodyzbackend.repository.ManufacturingJobRepository;
import com.example.woodyzbackend.repository.ManufacturingInvoiceRepository;
import com.example.woodyzbackend.repository.ManufacturingQuoteRequestRepository;
import com.example.woodyzbackend.repository.PartyRepository;
import com.fasterxml.jackson.databind.ObjectMapper;

class BillingServiceTest {
    private final ManufacturingInvoiceRepository invoiceRepository = org.mockito.Mockito.mock(ManufacturingInvoiceRepository.class);
    private final ManufacturingEstimateRepository estimateRepository = org.mockito.Mockito.mock(ManufacturingEstimateRepository.class);
    private final ManufacturingJobRepository jobRepository = org.mockito.Mockito.mock(ManufacturingJobRepository.class);
    private final ManufacturingQuoteRequestRepository quoteRepository = org.mockito.Mockito.mock(ManufacturingQuoteRequestRepository.class);
    private final PartyRepository partyRepository = org.mockito.Mockito.mock(PartyRepository.class);
    private final BillingPaymentRepository paymentRepository = org.mockito.Mockito.mock(BillingPaymentRepository.class);
    private final ExpenseRepository expenseRepository = org.mockito.Mockito.mock(ExpenseRepository.class);
    private final BillingService service = new BillingService(invoiceRepository, estimateRepository, jobRepository,
            quoteRepository, partyRepository, paymentRepository, expenseRepository, new ObjectMapper(),
            "27", "27AAACW1234A1Z5", "Test billing address");

    @Test
    void calculatesIntraStateAndInterStateGstOnDiscountedTaxableAmount() {
        Party intraStateParty = customer(27);
        when(partyRepository.findById(1L)).thenReturn(Optional.of(intraStateParty));
        var intra = service.preview(request());
        assertEquals("CGST_SGST", intra.getTaxMode());
        assertEquals(new BigDecimal("17.10"), intra.getCgst());
        assertEquals(new BigDecimal("17.10"), intra.getSgst());
        assertEquals(new BigDecimal("224.20"), intra.getGrandTotal());

        when(partyRepository.findById(2L)).thenReturn(Optional.of(customer(29)));
        BillingInvoiceRequestDTO interstateRequest = request();
        interstateRequest.setPartyId(2L);
        var inter = service.preview(interstateRequest);
        assertEquals("IGST", inter.getTaxMode());
        assertEquals(new BigDecimal("34.20"), inter.getIgst());
        assertEquals(BigDecimal.ZERO.setScale(2), inter.getCgst());
    }

    @Test
    void issuedInvoiceCannotBeEdited() {
        ManufacturingInvoice invoice = invoice("ISSUED", "100", "100", "0");
        when(invoiceRepository.findByIdForUpdate(3L)).thenReturn(Optional.of(invoice));

        assertThrows(IllegalArgumentException.class, () -> service.updateDraft(3L, request()));
    }

    @Test
    void acceptedEstimateConvertsToPartyLinkedDraftWithServerCalculatedTax() throws Exception {
        ManufacturingEstimate estimate = new ManufacturingEstimate();
        estimate.setId(8L);
        estimate.setQuoteId(4L);
        estimate.setStatus("ACCEPTED");
        estimate.setCustomerName("Customer");
        ManufacturingEstimateLineDTO line = new ManufacturingEstimateLineDTO();
        line.setDescription("Made-to-order plaque");
        line.setHsnSac("442010");
        line.setQuantity(new BigDecimal("1"));
        line.setRate(new BigDecimal("100"));
        line.setGstRate(new BigDecimal("18"));
        estimate.setLineItemsJson(new ObjectMapper().writeValueAsString(List.of(line)));
        Party party = customer(27);
        party.setBillingAddress("Customer address");
        when(estimateRepository.findById(8L)).thenReturn(Optional.of(estimate));
        when(invoiceRepository.findByEstimateId(8L)).thenReturn(Optional.empty());
        when(partyRepository.findById(1L)).thenReturn(Optional.of(party));
        when(jobRepository.findByEstimateId(8L)).thenReturn(Optional.empty());
        when(invoiceRepository.save(any(ManufacturingInvoice.class))).thenAnswer(invocation -> {
            ManufacturingInvoice saved = invocation.getArgument(0);
            saved.setId(9L);
            return saved;
        });

        EstimateInvoiceConversionDTO request = new EstimateInvoiceConversionDTO();
        request.setPartyId(1L);
        var result = service.convertEstimateToDraft(8L, request);

        assertEquals(9L, result.getId());
        assertEquals(1L, result.getPartyId());
        assertEquals("DRAFT", result.getStatus());
        assertEquals("CGST_SGST", result.getTaxMode());
        assertEquals(new BigDecimal("118.00"), result.getTotal());
        assertEquals("Customer address", result.getBillingAddress());
    }

    @Test
    void partialAndFullPaymentsUpdateBalanceAndStatus() {
        ManufacturingInvoice invoice = invoice("ISSUED", "100", "100", "0");
        invoice.setPartyId(2L);
        when(invoiceRepository.findByIdForUpdate(3L)).thenReturn(Optional.of(invoice));
        when(invoiceRepository.save(any(ManufacturingInvoice.class))).thenAnswer(invocation -> invocation.getArgument(0));
        when(paymentRepository.save(any(BillingPayment.class))).thenAnswer(invocation -> invocation.getArgument(0));

        service.recordPayment(3L, payment("40"), "finance-user");
        assertEquals("PARTIALLY_PAID", invoice.getStatus());
        assertEquals(new BigDecimal("60.00"), invoice.getBalanceDue());
        service.recordPayment(3L, payment("60"), "finance-user");

        assertEquals("PAID", invoice.getStatus());
        assertEquals(new BigDecimal("0.00"), invoice.getBalanceDue());
        assertEquals(new BigDecimal("100.00"), invoice.getAmountPaid());
        verify(paymentRepository, org.mockito.Mockito.times(2)).save(any(BillingPayment.class));
    }

    private Party customer(int stateCode) {
        Party party = new Party();
        party.setId((long) (stateCode == 27 ? 1 : 2));
        party.setPartyType("CUSTOMER");
        party.setName("Customer");
        party.setStateCode(String.format("%02d", stateCode));
        return party;
    }

    private BillingInvoiceRequestDTO request() {
        BillingLineDTO line = new BillingLineDTO();
        line.setDescription("Made-to-order plaque");
        line.setQuantity(new BigDecimal("2"));
        line.setUnitPrice(new BigDecimal("100"));
        line.setDiscountAmount(new BigDecimal("10"));
        line.setTaxRatePercent(new BigDecimal("18"));
        BillingInvoiceRequestDTO request = new BillingInvoiceRequestDTO();
        request.setPartyId(1L);
        request.setInvoiceDate(LocalDate.of(2026, 12, 1));
        request.setLines(List.of(line));
        return request;
    }

    private BillingPaymentRequestDTO payment(String amount) {
        BillingPaymentRequestDTO request = new BillingPaymentRequestDTO();
        request.setPaymentDate(LocalDate.of(2026, 12, 1));
        request.setAmount(new BigDecimal(amount));
        request.setMethod("UPI");
        return request;
    }

    private ManufacturingInvoice invoice(String status, String total, String balance, String paid) {
        ManufacturingInvoice invoice = new ManufacturingInvoice();
        invoice.setId(3L);
        invoice.setDocType("INVOICE");
        invoice.setStatus(status);
        invoice.setTotal(new BigDecimal(total));
        invoice.setBalanceDue(new BigDecimal(balance));
        invoice.setAmountPaid(new BigDecimal(paid));
        return invoice;
    }
}
