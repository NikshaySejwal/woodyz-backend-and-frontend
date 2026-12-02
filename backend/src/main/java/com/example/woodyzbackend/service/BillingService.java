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

import org.springframework.beans.factory.annotation.Value;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

import com.example.woodyzbackend.dto.BillingInvoiceRequestDTO;
import com.example.woodyzbackend.dto.BillingInvoiceResponseDTO;
import com.example.woodyzbackend.dto.BillingLineDTO;
import com.example.woodyzbackend.dto.BillingPaymentRequestDTO;
import com.example.woodyzbackend.dto.BillingPreviewDTO;
import com.example.woodyzbackend.dto.ExpenseRequestDTO;
import com.example.woodyzbackend.dto.EstimateInvoiceConversionDTO;
import com.example.woodyzbackend.dto.ManufacturingEstimateLineDTO;
import com.example.woodyzbackend.entity.ManufacturingEstimate;
import com.example.woodyzbackend.entity.BillingPayment;
import com.example.woodyzbackend.entity.Expense;
import com.example.woodyzbackend.entity.ManufacturingInvoice;
import com.example.woodyzbackend.entity.Party;
import com.example.woodyzbackend.repository.BillingPaymentRepository;
import com.example.woodyzbackend.repository.ExpenseRepository;
import com.example.woodyzbackend.repository.ManufacturingInvoiceRepository;
import com.example.woodyzbackend.repository.ManufacturingEstimateRepository;
import com.example.woodyzbackend.repository.ManufacturingJobRepository;
import com.example.woodyzbackend.repository.ManufacturingQuoteRequestRepository;
import com.example.woodyzbackend.repository.PartyRepository;
import com.fasterxml.jackson.core.JsonProcessingException;
import com.fasterxml.jackson.databind.ObjectMapper;
import com.example.woodyzbackend.exception.BillingConfigurationException;

@Service
public class BillingService {
    private static final BigDecimal ZERO = new BigDecimal("0.00");
    private static final Set<BigDecimal> GST_RATES = Set.of(new BigDecimal("0"), new BigDecimal("5"),
            new BigDecimal("12"), new BigDecimal("18"), new BigDecimal("28"));
    private static final Set<String> PAYMENT_METHODS = Set.of("UPI", "BANK_TRANSFER", "CASH", "CARD", "GATEWAY");
    private final ManufacturingInvoiceRepository invoiceRepository;
    private final ManufacturingEstimateRepository estimateRepository;
    private final ManufacturingJobRepository jobRepository;
    private final ManufacturingQuoteRequestRepository quoteRepository;
    private final PartyRepository partyRepository;
    private final BillingPaymentRepository paymentRepository;
    private final ExpenseRepository expenseRepository;
    private final ObjectMapper objectMapper;
    private final String companyStateCode;
    private final String companyGstin;
    private final String companyBillingAddress;

    public BillingService(ManufacturingInvoiceRepository invoiceRepository,
            ManufacturingEstimateRepository estimateRepository, ManufacturingJobRepository jobRepository,
            ManufacturingQuoteRequestRepository quoteRepository, PartyRepository partyRepository,
            BillingPaymentRepository paymentRepository, ExpenseRepository expenseRepository, ObjectMapper objectMapper,
            @Value("${app.company.state-code:}") String companyStateCode,
            @Value("${app.company.gstin:}") String companyGstin,
            @Value("${app.company.billing-address:}") String companyBillingAddress) {
        this.invoiceRepository = invoiceRepository;
        this.estimateRepository = estimateRepository;
        this.jobRepository = jobRepository;
        this.quoteRepository = quoteRepository;
        this.partyRepository = partyRepository;
        this.paymentRepository = paymentRepository;
        this.expenseRepository = expenseRepository;
        this.objectMapper = objectMapper;
        this.companyStateCode = companyStateCode;
        this.companyGstin = companyGstin;
        this.companyBillingAddress = companyBillingAddress;
    }

    public BillingPreviewDTO preview(BillingInvoiceRequestDTO request) {
        Party party = customer(request.getPartyId());
        return calculate(request.getLines(), party);
    }

    public List<BillingInvoiceResponseDTO> invoices() {
        return invoiceRepository.findAllByDocTypeOrderByCreatedAtDesc("INVOICE").stream()
                .map(this::response).collect(Collectors.toList());
    }

    public BillingInvoiceResponseDTO invoice(Long id) {
        ManufacturingInvoice invoice = invoiceRepository.findById(id)
                .orElseThrow(() -> new IllegalArgumentException("Invoice not found"));
        return response(invoice);
    }

    @Transactional
    public BillingInvoiceResponseDTO createDraft(BillingInvoiceRequestDTO request) {
        Party party = customer(request.getPartyId());
        BillingPreviewDTO totals = calculate(request.getLines(), party);
        ManufacturingInvoice invoice = new ManufacturingInvoice();
        applyInvoice(invoice, request, party, totals);
        invoice.setDocType("INVOICE");
        invoice.setStatus("DRAFT");
        invoice.setAmountPaid(ZERO);
        invoice.setBalanceDue(totals.getGrandTotal());
        invoice = invoiceRepository.save(invoice);
        invoice.setInvoiceNumber(fiscalNumber("INV", invoice.getInvoiceDate(), invoice.getId()));
        return response(invoiceRepository.save(invoice));
    }

    @Transactional
    public BillingInvoiceResponseDTO convertEstimateToDraft(Long estimateId, EstimateInvoiceConversionDTO request) {
        ManufacturingEstimate estimate = estimateRepository.findById(estimateId)
                .orElseThrow(() -> new IllegalArgumentException("Estimate not found"));
        if (!Set.of("ACCEPTED", "CONVERTED_TO_JOB").contains(estimate.getStatus())
                || invoiceRepository.findByEstimateId(estimateId).isPresent()) {
            throw new IllegalArgumentException("Only accepted estimates without an existing invoice can be converted");
        }
        Party party = customer(request.getPartyId());
        if (estimate.getCustomerGstin() != null && !estimate.getCustomerGstin().isBlank()
                && !estimate.getCustomerGstin().equalsIgnoreCase(party.getGstin())) {
            throw new IllegalArgumentException("Selected party GSTIN does not match the estimate");
        }
        List<ManufacturingEstimateLineDTO> estimateLines;
        try {
            estimateLines = objectMapper.readValue(estimate.getLineItemsJson(),
                    objectMapper.getTypeFactory().constructCollectionType(List.class, ManufacturingEstimateLineDTO.class));
        } catch (java.io.IOException exception) {
            throw new IllegalStateException("Stored estimate line items are invalid", exception);
        }
        List<BillingLineDTO> lines = estimateLines.stream().map(line -> {
            BillingLineDTO billingLine = new BillingLineDTO();
            billingLine.setDescription(line.getDescription());
            billingLine.setHsnSac(line.getHsnSac());
            billingLine.setQuantity(line.getQuantity());
            billingLine.setUnitPrice(line.getRate());
            billingLine.setDiscountAmount(ZERO);
            billingLine.setTaxRatePercent(line.getGstRate());
            return billingLine;
        }).collect(Collectors.toList());
        BillingInvoiceRequestDTO invoiceRequest = new BillingInvoiceRequestDTO();
        invoiceRequest.setPartyId(party.getId());
        invoiceRequest.setJobId(jobRepository.findByEstimateId(estimateId).map(job -> job.getId()).orElse(null));
        invoiceRequest.setInvoiceDate(LocalDate.now(ZoneId.of("Asia/Kolkata")));
        invoiceRequest.setLines(lines);
        BillingPreviewDTO totals = calculate(lines, party);
        ManufacturingInvoice invoice = new ManufacturingInvoice();
        applyInvoice(invoice, invoiceRequest, party, totals);
        invoice.setEstimateId(estimate.getId());
        invoice.setDocType("INVOICE");
        invoice.setStatus("DRAFT");
        invoice.setAmountPaid(ZERO);
        invoice.setBalanceDue(totals.getGrandTotal());
        invoice = invoiceRepository.save(invoice);
        invoice.setInvoiceNumber(fiscalNumber("INV", invoice.getInvoiceDate(), invoice.getId()));
        return response(invoiceRepository.save(invoice));
    }

    @Transactional
    public BillingInvoiceResponseDTO updateDraft(Long id, BillingInvoiceRequestDTO request) {
        ManufacturingInvoice invoice = invoiceRepository.findByIdForUpdate(id)
                .orElseThrow(() -> new IllegalArgumentException("Invoice not found"));
        requireDraft(invoice);
        Party party = customer(request.getPartyId());
        BillingPreviewDTO totals = calculate(request.getLines(), party);
        applyInvoice(invoice, request, party, totals);
        invoice.setBalanceDue(totals.getGrandTotal().subtract(invoice.getAmountPaid()));
        return response(invoiceRepository.save(invoice));
    }

    @Transactional
    public BillingInvoiceResponseDTO issue(Long id) {
        ManufacturingInvoice invoice = invoiceRepository.findByIdForUpdate(id)
                .orElseThrow(() -> new IllegalArgumentException("Invoice not found"));
        requireDraft(invoice);
        companyDetailsRequired();
        if (invoice.getPartyId() == null || invoice.getCustomerStateCode() == null) {
            throw new IllegalArgumentException("Invoice customer must have a GST state code");
        }
        invoice.setStatus("ISSUED");
        invoice.setBalanceDue(invoice.getTotal().subtract(invoice.getAmountPaid()));
        invoice = invoiceRepository.save(invoice);
        if (invoice.getEstimateId() != null) {
            ManufacturingEstimate estimate = estimateRepository.findById(invoice.getEstimateId())
                    .orElseThrow(() -> new IllegalStateException("Linked estimate not found"));
            boolean hasJob = jobRepository.findByEstimateId(estimate.getId()).isPresent();
            estimate.setStatus(hasJob ? "JOB_AND_INVOICED" : "INVOICED");
            estimate.setUpdatedAt(java.time.LocalDateTime.now());
            estimateRepository.save(estimate);
            com.example.woodyzbackend.entity.ManufacturingQuoteRequest quote = quoteRepository.findById(estimate.getQuoteId())
                    .orElseThrow(() -> new IllegalStateException("Linked manufacturing quote not found"));
            quote.setStatus("WON");
            quoteRepository.save(quote);
        }
        return response(invoice);
    }

    @Transactional
    public BillingInvoiceResponseDTO updateStatus(Long id, String status) {
        ManufacturingInvoice invoice = invoiceRepository.findByIdForUpdate(id)
                .orElseThrow(() -> new IllegalArgumentException("Invoice not found"));
        String next = status == null ? "" : status.trim().toUpperCase(Locale.ROOT);
        boolean valid = "DRAFT".equals(invoice.getStatus()) && "CANCELLED".equals(next)
                || Set.of("ISSUED", "PARTIALLY_PAID", "PAID").contains(invoice.getStatus())
                        && Set.of("CANCELLED", "CREDIT_NOTE").contains(next);
        if (!valid || "CANCELLED".equals(next) && invoice.getAmountPaid().signum() > 0) {
            throw new IllegalArgumentException("Invalid invoice status transition");
        }
        invoice.setStatus(next);
        return response(invoiceRepository.save(invoice));
    }

    @Transactional
    public BillingPayment recordPayment(Long invoiceId, BillingPaymentRequestDTO request, String actor) {
        ManufacturingInvoice invoice = invoiceRepository.findByIdForUpdate(invoiceId)
                .orElseThrow(() -> new IllegalArgumentException("Invoice not found"));
        if (!Set.of("ISSUED", "PARTIALLY_PAID").contains(invoice.getStatus())) {
            throw new IllegalArgumentException("Payments can only be recorded against issued, unpaid invoices");
        }
        String method = request.getMethod().trim().toUpperCase(Locale.ROOT);
        if (!PAYMENT_METHODS.contains(method) || request.getAmount().signum() <= 0
                || request.getAmount().compareTo(invoice.getBalanceDue()) > 0) {
            throw new IllegalArgumentException("Payment method or amount is invalid");
        }
        BillingPayment payment = new BillingPayment();
        payment.setInvoiceId(invoice.getId());
        payment.setPartyId(invoice.getPartyId());
        payment.setPaymentDate(request.getPaymentDate());
        payment.setAmount(money(request.getAmount()));
        payment.setMethod(method);
        payment.setReferenceNo(trimNullable(request.getReferenceNo()));
        payment.setNotes(trimNullable(request.getNotes()));
        payment.setActorUsername(actor);
        invoice.setAmountPaid(money(invoice.getAmountPaid().add(payment.getAmount())));
        invoice.setBalanceDue(money(invoice.getTotal().subtract(invoice.getAmountPaid())));
        invoice.setStatus(invoice.getBalanceDue().signum() == 0 ? "PAID" : "PARTIALLY_PAID");
        invoiceRepository.save(invoice);
        return paymentRepository.save(payment);
    }

    public List<BillingPayment> payments() {
        return paymentRepository.findAllByOrderByPaymentDateDesc();
    }

    public List<BillingPayment> paymentsForInvoice(Long id) {
        return paymentRepository.findAllByInvoiceIdOrderByPaymentDateDesc(id);
    }

    @Transactional
    public Expense createExpense(ExpenseRequestDTO request, String actor) {
        String method = request.getPaymentMethod().trim().toUpperCase(Locale.ROOT);
        if (!PAYMENT_METHODS.contains(method) || request.getAmount().signum() <= 0
                || request.getGstAmount().signum() < 0 || request.getGstAmount().compareTo(request.getAmount()) > 0) {
            throw new IllegalArgumentException("Expense amount, GST, or payment method is invalid");
        }
        if (request.getSupplierId() != null) {
            Party supplier = partyRepository.findById(request.getSupplierId())
                    .orElseThrow(() -> new IllegalArgumentException("Supplier not found"));
            if (!Set.of("SUPPLIER", "BOTH").contains(supplier.getPartyType())) {
                throw new IllegalArgumentException("Expense supplier must be a supplier party");
            }
        }
        Expense expense = new Expense();
        expense.setExpenseDate(request.getExpenseDate());
        expense.setCategory(request.getCategory().trim());
        expense.setSupplierId(request.getSupplierId());
        expense.setAmount(money(request.getAmount()));
        expense.setGstAmount(money(request.getGstAmount()));
        expense.setPaymentMethod(method);
        expense.setReferenceNo(trimNullable(request.getReferenceNo()));
        expense.setNotes(trimNullable(request.getNotes()));
        expense.setActorUsername(actor);
        return expenseRepository.save(expense);
    }

    public List<Expense> expenses() {
        return expenseRepository.findAllByOrderByExpenseDateDesc();
    }

    public Map<String, Object> summary() {
        List<ManufacturingInvoice> invoices = invoiceRepository.findAllByDocTypeOrderByCreatedAtDesc("INVOICE");
        BigDecimal billed = invoices.stream()
                .filter(invoice -> !Set.of("DRAFT", "CANCELLED", "CREDIT_NOTE").contains(invoice.getStatus()))
                .map(ManufacturingInvoice::getTotal).reduce(ZERO, BigDecimal::add);
        BigDecimal collected = invoices.stream().map(ManufacturingInvoice::getAmountPaid)
                .reduce(ZERO, BigDecimal::add);
        long unpaid = invoices.stream().filter(invoice -> Set.of("ISSUED", "PARTIALLY_PAID")
                .contains(invoice.getStatus())).count();
        return Map.of("billed", money(billed), "collected", money(collected), "unpaidInvoices", unpaid);
    }

    private BillingPreviewDTO calculate(List<BillingLineDTO> requestedLines, Party party) {
        companyDetailsRequired();
        if (party.getStateCode() == null || !party.getStateCode().matches("[0-9]{2}")) {
            throw new IllegalArgumentException("Customer must have a two-digit GST state code");
        }
        boolean interstate = !companyStateCode.equals(party.getStateCode());
        String taxMode = interstate ? "IGST" : "CGST_SGST";
        BigDecimal subtotal = ZERO;
        BigDecimal discountTotal = ZERO;
        BigDecimal cgst = ZERO;
        BigDecimal sgst = ZERO;
        BigDecimal igst = ZERO;
        List<BillingLineDTO> lines = new ArrayList<>();
        for (BillingLineDTO requested : requestedLines) {
            BigDecimal rate = requested.getTaxRatePercent();
            if (rate == null || requested.getQuantity().signum() <= 0 || requested.getUnitPrice().signum() < 0
                    || requested.getDiscountAmount().signum() < 0
                    || GST_RATES.stream().noneMatch(allowed -> allowed.compareTo(rate) == 0)) {
                throw new IllegalArgumentException("Invoice line quantity, price, discount, or GST rate is invalid");
            }
            BigDecimal gross = money(requested.getQuantity().multiply(requested.getUnitPrice()));
            if (requested.getDiscountAmount().compareTo(gross) > 0) {
                throw new IllegalArgumentException("Line discount cannot exceed its gross amount");
            }
            BigDecimal taxable = money(gross.subtract(requested.getDiscountAmount()));
            BigDecimal tax = money(taxable.multiply(rate).divide(new BigDecimal("100"), 4, RoundingMode.HALF_UP));
            BigDecimal lineCgst = interstate ? ZERO : money(tax.divide(new BigDecimal("2"), 2, RoundingMode.HALF_UP));
            BigDecimal lineSgst = interstate ? ZERO : money(tax.subtract(lineCgst));
            BigDecimal lineIgst = interstate ? tax : ZERO;
            requested.setTaxableAmount(taxable);
            requested.setCgstAmount(lineCgst);
            requested.setSgstAmount(lineSgst);
            requested.setIgstAmount(lineIgst);
            subtotal = subtotal.add(gross);
            discountTotal = discountTotal.add(requested.getDiscountAmount());
            cgst = cgst.add(lineCgst);
            sgst = sgst.add(lineSgst);
            igst = igst.add(lineIgst);
            lines.add(requested);
        }
        BigDecimal grandTotal = money(subtotal.subtract(discountTotal).add(cgst).add(sgst).add(igst));
        return new BillingPreviewDTO(taxMode, lines, money(subtotal), money(discountTotal), money(cgst),
                money(sgst), money(igst), grandTotal);
    }

    private void applyInvoice(ManufacturingInvoice invoice, BillingInvoiceRequestDTO request, Party party,
            BillingPreviewDTO totals) {
        invoice.setPartyId(party.getId());
        invoice.setCustomerName(trimNullable(party.getBusinessName()) == null ? party.getName() : party.getBusinessName());
        invoice.setCustomerGstin(party.getGstin());
        invoice.setCustomerStateCode(party.getStateCode());
        invoice.setBillingAddress(party.getBillingAddress());
        invoice.setShippingAddress(party.getShippingAddress());
        invoice.setOrderId(request.getOrderId());
        invoice.setJobId(request.getJobId());
        invoice.setInvoiceDate(request.getInvoiceDate() == null ? LocalDate.now(ZoneId.of("Asia/Kolkata"))
                : request.getInvoiceDate());
        invoice.setTaxMode(totals.getTaxMode());
        invoice.setLineItemsJson(writeLines(totals.getLines()));
        invoice.setSubtotal(totals.getSubtotal());
        invoice.setDiscountTotal(totals.getDiscountTotal());
        invoice.setCgst(totals.getCgst());
        invoice.setSgst(totals.getSgst());
        invoice.setIgst(totals.getIgst());
        invoice.setTotal(totals.getGrandTotal());
    }

    private Party customer(Long id) {
        Party party = partyRepository.findById(id)
                .orElseThrow(() -> new IllegalArgumentException("Customer party not found"));
        if (!Set.of("CUSTOMER", "BOTH").contains(party.getPartyType())) {
            throw new IllegalArgumentException("Invoice recipient must be a customer party");
        }
        return party;
    }

    private String writeLines(List<BillingLineDTO> lines) {
        try {
            return objectMapper.writeValueAsString(lines);
        } catch (JsonProcessingException exception) {
            throw new IllegalStateException("Invoice line items could not be stored", exception);
        }
    }

    private BillingInvoiceResponseDTO response(ManufacturingInvoice invoice) {
        return BillingInvoiceResponseDTO.from(invoice, objectMapper, "Woodyz Manufacturing Private Limited",
                companyGstin, companyStateCode, companyBillingAddress);
    }

    private void companyDetailsRequired() {
        if (companyStateCode == null || !companyStateCode.matches("[0-9]{2}")
                || companyGstin == null || companyGstin.isBlank()
                || companyBillingAddress == null || companyBillingAddress.isBlank()) {
            throw new BillingConfigurationException("Set APP_COMPANY_GST_STATE_CODE, APP_COMPANY_GSTIN, and APP_COMPANY_BILLING_ADDRESS before billing");
        }
    }

    private void requireDraft(ManufacturingInvoice invoice) {
        if (!"INVOICE".equals(invoice.getDocType()) || !"DRAFT".equals(invoice.getStatus())) {
            throw new IllegalArgumentException("Only draft invoices can be edited or issued");
        }
    }

    private String fiscalNumber(String prefix, LocalDate date, Long id) {
        int year = date.getYear();
        int startYear = date.getMonthValue() >= 4 ? year : year - 1;
        return String.format(Locale.ROOT, "%s-%d-%02d-%04d", prefix, startYear,
                (startYear + 1) % 100, id);
    }

    private BigDecimal money(BigDecimal value) {
        return value.setScale(2, RoundingMode.HALF_UP);
    }

    private String trimNullable(String value) {
        return value == null || value.trim().isEmpty() ? null : value.trim();
    }
}
