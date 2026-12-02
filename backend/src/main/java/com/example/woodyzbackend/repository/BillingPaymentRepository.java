package com.example.woodyzbackend.repository;

import java.util.List;

import org.springframework.data.jpa.repository.JpaRepository;

import com.example.woodyzbackend.entity.BillingPayment;

public interface BillingPaymentRepository extends JpaRepository<BillingPayment, Long> {
    List<BillingPayment> findAllByOrderByPaymentDateDesc();
    List<BillingPayment> findAllByInvoiceIdOrderByPaymentDateDesc(Long invoiceId);
}
