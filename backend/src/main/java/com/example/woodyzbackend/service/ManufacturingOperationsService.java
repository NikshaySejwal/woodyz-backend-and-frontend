package com.example.woodyzbackend.service;

import java.io.IOException;
import java.math.BigDecimal;
import java.math.RoundingMode;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.ZoneId;
import java.util.List;
import java.util.Locale;
import java.util.Set;

import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

import com.example.woodyzbackend.dto.ManufacturingEstimateCreateDTO;
import com.example.woodyzbackend.dto.ManufacturingEstimateLineDTO;
import com.example.woodyzbackend.dto.ManufacturingJobUpdateDTO;
import com.example.woodyzbackend.entity.ManufacturingEstimate;
import com.example.woodyzbackend.entity.ManufacturingInvoice;
import com.example.woodyzbackend.entity.ManufacturingJob;
import com.example.woodyzbackend.entity.ManufacturingQuoteRequest;
import com.example.woodyzbackend.repository.ManufacturingEstimateRepository;
import com.example.woodyzbackend.repository.ManufacturingInvoiceRepository;
import com.example.woodyzbackend.repository.ManufacturingJobRepository;
import com.example.woodyzbackend.repository.ManufacturingQuoteRequestRepository;
import com.fasterxml.jackson.databind.ObjectMapper;

@Service
public class ManufacturingOperationsService {

    private static final BigDecimal ZERO = new BigDecimal("0.00");
    private static final Set<String> ESTIMATE_STATUSES = Set.of("DRAFT", "SENT", "ACCEPTED", "DECLINED");
    private static final List<String> JOB_STATUSES = List.of("NOT_STARTED", "IN_PRODUCTION", "QC", "READY", "DELIVERED");
    private final ManufacturingEstimateRepository estimateRepository;
    private final ManufacturingJobRepository jobRepository;
    private final ManufacturingInvoiceRepository invoiceRepository;
    private final ManufacturingQuoteRequestRepository quoteRepository;
    private final ObjectMapper objectMapper;

    public ManufacturingOperationsService(ManufacturingEstimateRepository estimateRepository,
            ManufacturingJobRepository jobRepository, ManufacturingInvoiceRepository invoiceRepository,
            ManufacturingQuoteRequestRepository quoteRepository, ObjectMapper objectMapper) {
        this.estimateRepository = estimateRepository;
        this.jobRepository = jobRepository;
        this.invoiceRepository = invoiceRepository;
        this.quoteRepository = quoteRepository;
        this.objectMapper = objectMapper;
    }

    public List<ManufacturingEstimate> estimates() {
        return estimateRepository.findAllByOrderByCreatedAtDesc();
    }

    @Transactional
    public ManufacturingEstimate createEstimate(ManufacturingEstimateCreateDTO request) {
        ManufacturingQuoteRequest quote = quoteRepository.findById(request.getQuoteId())
                .orElseThrow(() -> new IllegalArgumentException("Quote not found"));
        if (!"QUALIFIED".equals(quote.getStatus())) {
            throw new IllegalArgumentException("Only qualified quotes can be estimated");
        }
        ManufacturingEstimate estimate = new ManufacturingEstimate();
        estimate.setQuoteId(quote.getId());
        applyEstimate(estimate, request);
        estimate = estimateRepository.save(estimate);
        estimate.setEstimateNumber(fiscalNumber("EST", LocalDate.now(ZoneId.of("Asia/Kolkata")), estimate.getId()));
        return estimateRepository.save(estimate);
    }

    @Transactional
    public ManufacturingEstimate updateEstimate(Long id, ManufacturingEstimateCreateDTO request) {
        ManufacturingEstimate estimate = estimateRepository.findById(id)
                .orElseThrow(() -> new IllegalArgumentException("Estimate not found"));
        if (!"DRAFT".equals(estimate.getStatus()) || !estimate.getQuoteId().equals(request.getQuoteId())) {
            throw new IllegalArgumentException("Only draft estimates can be edited without changing their quote");
        }
        applyEstimate(estimate, request);
        estimate.setUpdatedAt(LocalDateTime.now());
        return estimateRepository.save(estimate);
    }

    @Transactional
    public ManufacturingEstimate updateEstimateStatus(Long id, String status) {
        ManufacturingEstimate estimate = estimateRepository.findById(id)
                .orElseThrow(() -> new IllegalArgumentException("Estimate not found"));
        String next = status.trim().toUpperCase(Locale.ROOT);
        boolean valid = "DRAFT".equals(estimate.getStatus()) && "SENT".equals(next)
                || "SENT".equals(estimate.getStatus()) && Set.of("ACCEPTED", "DECLINED").contains(next);
        if (!valid || !ESTIMATE_STATUSES.contains(next)) {
            throw new IllegalArgumentException("Invalid estimate status transition");
        }
        estimate.setStatus(next);
        estimate.setUpdatedAt(LocalDateTime.now());
        if ("SENT".equals(next)) {
            ManufacturingQuoteRequest quote = quoteRepository.findById(estimate.getQuoteId())
                    .orElseThrow(() -> new IllegalStateException("Linked quote not found"));
            quote.setStatus("ESTIMATE_SENT");
            quoteRepository.save(quote);
        }
        return estimateRepository.save(estimate);
    }

    @Transactional
    public ManufacturingJob convertToJob(Long estimateId) {
        ManufacturingEstimate estimate = estimateForJob(estimateId);
        if (jobRepository.findByEstimateId(estimateId).isPresent()) {
            throw new IllegalArgumentException("Estimate already has a manufacturing job");
        }
        boolean alreadyInvoiced = invoiceRepository.findByEstimateId(estimateId).isPresent();
        ManufacturingJob job = new ManufacturingJob();
        job.setEstimateId(estimateId);
        job = jobRepository.save(job);
        job.setJobNumber(number("JOB-", job.getId()));
        jobRepository.save(job);
        estimate.setStatus(alreadyInvoiced ? "JOB_AND_INVOICED" : "CONVERTED_TO_JOB");
        estimate.setUpdatedAt(LocalDateTime.now());
        estimateRepository.save(estimate);
        markQuoteWon(estimate.getQuoteId());
        return job;
    }

    @Transactional
    public ManufacturingInvoice convertToInvoice(Long estimateId) {
        ManufacturingEstimate estimate = estimateForInvoice(estimateId);
        if (invoiceRepository.findByEstimateId(estimateId).isPresent()) {
            throw new IllegalArgumentException("Estimate already has an invoice");
        }
        boolean alreadyHasJob = jobRepository.findByEstimateId(estimateId).isPresent();
        ManufacturingInvoice invoice = new ManufacturingInvoice();
        invoice.setEstimateId(estimate.getId());
        invoice.setDocType("INVOICE");
        invoice.setCustomerName(estimate.getCustomerName());
        invoice.setCustomerGstin(estimate.getCustomerGstin());
        invoice.setTaxMode(estimate.getTaxMode());
        invoice.setLineItemsJson(estimate.getLineItemsJson());
        invoice.setSubtotal(estimate.getSubtotal());
        invoice.setCgst(estimate.getCgst());
        invoice.setSgst(estimate.getSgst());
        invoice.setIgst(estimate.getIgst());
        invoice.setTotal(estimate.getTotal());
        invoice.setDiscountTotal(BigDecimal.ZERO);
        invoice.setAmountPaid(BigDecimal.ZERO);
        invoice.setBalanceDue(estimate.getTotal());
        invoice = invoiceRepository.save(invoice);
        invoice.setInvoiceNumber(fiscalNumber("INV", LocalDate.now(ZoneId.of("Asia/Kolkata")), invoice.getId()));
        invoiceRepository.save(invoice);
        estimate.setStatus(alreadyHasJob ? "JOB_AND_INVOICED" : "INVOICED");
        estimate.setUpdatedAt(LocalDateTime.now());
        estimateRepository.save(estimate);
        markQuoteWon(estimate.getQuoteId());
        return invoice;
    }

    public List<ManufacturingJob> jobs() {
        return jobRepository.findAllByOrderByUpdatedAtDesc();
    }

    @Transactional
    public ManufacturingJob updateJob(Long id, ManufacturingJobUpdateDTO update) {
        ManufacturingJob job = jobRepository.findById(id)
                .orElseThrow(() -> new IllegalArgumentException("Manufacturing job not found"));
        String next = update.getStatus().trim().toUpperCase(Locale.ROOT);
        if (!validJobTransition(job.getStatus(), next)) {
            throw new IllegalArgumentException("Invalid job status transition");
        }
        if (update.getEstimatedMaterialCost() != null && update.getEstimatedMaterialCost().signum() < 0
                || update.getActualMaterialCost() != null && update.getActualMaterialCost().signum() < 0) {
            throw new IllegalArgumentException("Material costs cannot be negative");
        }
        job.setStatus(next);
        job.setTargetDeliveryDate(update.getTargetDeliveryDate());
        job.setActualDeliveryDate(update.getActualDeliveryDate() != null ? update.getActualDeliveryDate()
                : "DELIVERED".equals(next) ? LocalDate.now() : null);
        job.setMaterialNotes(trimNullable(update.getMaterialNotes()));
        job.setEstimatedMaterialCost(update.getEstimatedMaterialCost());
        job.setActualMaterialCost(update.getActualMaterialCost());
        job.setUpdatedAt(LocalDateTime.now());
        return jobRepository.save(job);
    }

    public List<ManufacturingInvoice> invoices() {
        return invoiceRepository.findAllByOrderByCreatedAtDesc();
    }

    public ManufacturingInvoice invoice(Long id) {
        return invoiceRepository.findById(id).orElse(null);
    }

    private void applyEstimate(ManufacturingEstimate estimate, ManufacturingEstimateCreateDTO request) {
        String taxMode = request.getTaxMode().trim().toUpperCase(Locale.ROOT);
        if (!Set.of("IGST", "CGST_SGST").contains(taxMode)) {
            throw new IllegalArgumentException("Tax mode must be IGST or CGST_SGST");
        }
        BigDecimal subtotal = ZERO;
        BigDecimal totalTax = ZERO;
        for (ManufacturingEstimateLineDTO line : request.getLineItems()) {
            if (line.getQuantity().signum() <= 0 || line.getRate().signum() < 0
                    || line.getGstRate().signum() < 0 || line.getGstRate().compareTo(new BigDecimal("100")) > 0) {
                throw new IllegalArgumentException("Invalid estimate line quantity, rate, or GST rate");
            }
            BigDecimal lineSubtotal = line.getQuantity().multiply(line.getRate()).setScale(2, RoundingMode.HALF_UP);
            subtotal = subtotal.add(lineSubtotal);
            totalTax = totalTax.add(lineSubtotal.multiply(line.getGstRate())
                    .divide(new BigDecimal("100"), 2, RoundingMode.HALF_UP));
        }
        subtotal = subtotal.setScale(2, RoundingMode.HALF_UP);
        totalTax = totalTax.setScale(2, RoundingMode.HALF_UP);
        BigDecimal cgst = "IGST".equals(taxMode) ? ZERO : totalTax.divide(new BigDecimal("2"), 2, RoundingMode.HALF_UP);
        BigDecimal sgst = "IGST".equals(taxMode) ? ZERO : totalTax.subtract(cgst);
        BigDecimal igst = "IGST".equals(taxMode) ? totalTax : ZERO;
        estimate.setCustomerName(request.getCustomerName().trim());
        estimate.setCustomerGstin(trimNullable(request.getCustomerGstin()));
        estimate.setExpiryDate(request.getExpiryDate());
        estimate.setTaxMode(taxMode);
        estimate.setLineItemsJson(writeItems(request.getLineItems()));
        estimate.setSubtotal(subtotal);
        estimate.setCgst(cgst);
        estimate.setSgst(sgst);
        estimate.setIgst(igst);
        estimate.setTotal(subtotal.add(totalTax).setScale(2, RoundingMode.HALF_UP));
    }

    private ManufacturingEstimate estimateForJob(Long estimateId) {
        ManufacturingEstimate estimate = estimateRepository.findById(estimateId)
                .orElseThrow(() -> new IllegalArgumentException("Estimate not found"));
        if (!Set.of("ACCEPTED", "INVOICED").contains(estimate.getStatus())) {
            throw new IllegalArgumentException("Only accepted estimates can be converted");
        }
        return estimate;
    }

    private ManufacturingEstimate estimateForInvoice(Long estimateId) {
        ManufacturingEstimate estimate = estimateRepository.findById(estimateId)
                .orElseThrow(() -> new IllegalArgumentException("Estimate not found"));
        if (!Set.of("ACCEPTED", "CONVERTED_TO_JOB").contains(estimate.getStatus())) {
            throw new IllegalArgumentException("Only accepted estimates can be converted");
        }
        return estimate;
    }

    private void markQuoteWon(Long quoteId) {
        ManufacturingQuoteRequest quote = quoteRepository.findById(quoteId)
                .orElseThrow(() -> new IllegalStateException("Linked quote not found"));
        quote.setStatus("WON");
        quoteRepository.save(quote);
    }

    private boolean validJobTransition(String current, String next) {
        if ("CANCELLED".equals(next)) {
            return !"DELIVERED".equals(current) && !"CANCELLED".equals(current);
        }
        if (!JOB_STATUSES.contains(next) || "DELIVERED".equals(current) || "CANCELLED".equals(current)) {
            return false;
        }
        return JOB_STATUSES.indexOf(next) == JOB_STATUSES.indexOf(current)
                || JOB_STATUSES.indexOf(next) == JOB_STATUSES.indexOf(current) + 1;
    }

    private String writeItems(List<ManufacturingEstimateLineDTO> items) {
        try {
            return objectMapper.writeValueAsString(items);
        } catch (IOException exception) {
            throw new IllegalStateException("Estimate line items could not be stored", exception);
        }
    }

    private String number(String prefix, Long id) {
        return prefix + String.format(Locale.ROOT, "%06d", id);
    }

    private String fiscalNumber(String prefix, LocalDate date, Long id) {
        int startYear = date.getMonthValue() >= 4 ? date.getYear() : date.getYear() - 1;
        return String.format(Locale.ROOT, "%s-%d-%02d-%04d", prefix, startYear, (startYear + 1) % 100, id);
    }

    private String trimNullable(String value) {
        if (value == null || value.trim().isEmpty()) {
            return null;
        }
        return value.trim();
    }
}
