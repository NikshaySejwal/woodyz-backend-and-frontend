package com.example.woodyzbackend.service;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.mockito.ArgumentMatchers.any;
import static org.mockito.Mockito.when;

import java.math.BigDecimal;
import java.util.List;
import java.util.Optional;

import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.extension.ExtendWith;
import org.mockito.Mock;
import org.mockito.junit.jupiter.MockitoExtension;

import com.example.woodyzbackend.dto.ManufacturingEstimateCreateDTO;
import com.example.woodyzbackend.dto.ManufacturingEstimateLineDTO;
import com.example.woodyzbackend.entity.ManufacturingEstimate;
import com.example.woodyzbackend.entity.ManufacturingQuoteRequest;
import com.example.woodyzbackend.repository.ManufacturingEstimateRepository;
import com.example.woodyzbackend.repository.ManufacturingInvoiceRepository;
import com.example.woodyzbackend.repository.ManufacturingJobRepository;
import com.example.woodyzbackend.repository.ManufacturingQuoteRequestRepository;
import com.fasterxml.jackson.databind.ObjectMapper;

@ExtendWith(MockitoExtension.class)
class ManufacturingOperationsServiceTest {

    @Mock
    private ManufacturingEstimateRepository estimateRepository;
    @Mock
    private ManufacturingJobRepository jobRepository;
    @Mock
    private ManufacturingInvoiceRepository invoiceRepository;
    @Mock
    private ManufacturingQuoteRequestRepository quoteRepository;

    @Test
    void estimateCalculatesSplitGstAndGetsSequentialNumber() {
        ManufacturingQuoteRequest quote = new ManufacturingQuoteRequest();
        quote.setId(12L);
        quote.setStatus("QUALIFIED");
        when(quoteRepository.findById(12L)).thenReturn(Optional.of(quote));
        when(estimateRepository.save(any())).thenAnswer(invocation -> {
            ManufacturingEstimate estimate = invocation.getArgument(0);
            estimate.setId(7L);
            return estimate;
        });

        ManufacturingEstimate estimate = service().createEstimate(estimateRequest());

        assertTrue(estimate.getEstimateNumber().matches("EST-\\d{4}-\\d{2}-0007"));
        assertEquals(new BigDecimal("200.00"), estimate.getSubtotal());
        assertEquals(new BigDecimal("18.00"), estimate.getCgst());
        assertEquals(new BigDecimal("18.00"), estimate.getSgst());
        assertEquals(new BigDecimal("0.00"), estimate.getIgst());
        assertEquals(new BigDecimal("236.00"), estimate.getTotal());
    }

    @Test
    void estimateCannotBeCreatedFromUnqualifiedQuote() {
        ManufacturingQuoteRequest quote = new ManufacturingQuoteRequest();
        quote.setId(12L);
        quote.setStatus("NEW");
        when(quoteRepository.findById(12L)).thenReturn(Optional.of(quote));

        assertThrows(IllegalArgumentException.class, () -> service().createEstimate(estimateRequest()));
    }

    private ManufacturingOperationsService service() {
        return new ManufacturingOperationsService(estimateRepository, jobRepository, invoiceRepository,
                quoteRepository, new ObjectMapper());
    }

    private ManufacturingEstimateCreateDTO estimateRequest() {
        ManufacturingEstimateLineDTO line = new ManufacturingEstimateLineDTO();
        line.setDescription("Custom award");
        line.setQuantity(new BigDecimal("2"));
        line.setRate(new BigDecimal("100"));
        line.setGstRate(new BigDecimal("18"));
        ManufacturingEstimateCreateDTO request = new ManufacturingEstimateCreateDTO();
        request.setQuoteId(12L);
        request.setCustomerName("Buyer");
        request.setTaxMode("CGST_SGST");
        request.setLineItems(List.of(line));
        return request;
    }
}
