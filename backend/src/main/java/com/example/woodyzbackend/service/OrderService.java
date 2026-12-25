package com.example.woodyzbackend.service;

import java.time.LocalDate;
import java.util.List;

import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.data.domain.Page;
import org.springframework.data.domain.Pageable;
import org.springframework.security.core.Authentication;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.transaction.support.TransactionSynchronization;
import org.springframework.transaction.support.TransactionSynchronizationManager;

import com.example.woodyzbackend.dto.CheckoutItemRequest;
import com.example.woodyzbackend.entity.Order;
import com.example.woodyzbackend.entity.OrderStatusHistory;
import com.example.woodyzbackend.entity.Product;
import com.example.woodyzbackend.entity.User;
import com.example.woodyzbackend.repository.OrderRepository;
import com.example.woodyzbackend.repository.OrderStatusHistoryRepository;
import com.example.woodyzbackend.repository.ProductRepository;
import com.example.woodyzbackend.repository.UserRepository;

@Service
public class OrderService {

    @Autowired
    private OrderRepository orderRepository;

    @Autowired
    private EmailService emailService;

    @Autowired
    private OrderStatusHistoryRepository orderStatusHistoryRepository;

    @Autowired
    private UserRepository userRepository;

    @Autowired
    private ProductRepository productRepository;

    @Autowired
    private StripeService stripeService;

    @Autowired
    private CouponService couponService;

    @Autowired(required = false)
    private DemoPaymentService demoPaymentService;

    public Iterable<Order> getAllOrders() {
        return orderRepository.findAll(com.example.woodyzbackend.config.Pagination.request(0, 100)).getContent();
    }

    public Page<Order> getAllOrders(Pageable pageable) {
        return orderRepository.findAll(pageable);
    }

    public Iterable<Order> getOrdersByUserId(Long userId) {
        return orderRepository.findByUserId(userId);
    }

    public Iterable<Order> getOrdersForCurrentUser() {
        String username = org.springframework.security.core.context.SecurityContextHolder.getContext()
                .getAuthentication().getName();
        User currentUser = userRepository.findByUsername(username);
        return currentUser == null ? java.util.Collections.emptyList()
                : orderRepository.findByUserId(currentUser.getId(),
                        com.example.woodyzbackend.config.Pagination.request(0, 100)).getContent();
    }

    public Page<Order> getOrdersForCurrentUser(Pageable pageable) {
        String username = org.springframework.security.core.context.SecurityContextHolder.getContext()
                .getAuthentication().getName();
        User currentUser = userRepository.findByUsername(username);
        return currentUser == null ? Page.empty(pageable) : orderRepository.findByUserId(currentUser.getId(), pageable);
    }

    @SuppressWarnings("null")
    public Order getOrderById(Long id) {
        return orderRepository.findById(id).orElse(null);
    }

    public List<OrderStatusHistory> getOrderHistory(Long orderId) {
        return orderStatusHistoryRepository.findByOrderIdOrderByUpdatedAtAsc(orderId);
    }

    public boolean canAccessOrder(Order order, Authentication authentication) {
        if (authentication == null || !authentication.isAuthenticated()) {
            return false;
        }
        if (isAdmin(authentication)) {
            return true;
        }
        User currentUser = userRepository.findByUsername(authentication.getName());
        return order.getUserId() != null && currentUser != null && order.getUserId().equals(currentUser.getId());
    }

    @Transactional
    public Order saveCustomerOrder(Order order, Authentication authentication) {
        User currentUser = userRepository.findByUsername(authentication.getName());
        if (currentUser == null) {
            throw new IllegalStateException("Authenticated user was not found");
        }
        order.setId(null);
        order.setUserId(currentUser.getId());
        order.setCustomerEmail(currentUser.getEmail());
        String submittedDeliveryAddress = order.getDeliveryAddress() == null
                ? "" : order.getDeliveryAddress().trim();
        if (submittedDeliveryAddress.length() > 500) {
            throw new IllegalArgumentException("Delivery address is too long");
        }
        order.setDeliveryAddress(submittedDeliveryAddress.isEmpty()
                ? currentUser.getAddress() : submittedDeliveryAddress);
        if (order.getPaymentIntentId() == null || order.getItems() == null || order.getItems().isEmpty()) {
            throw new IllegalArgumentException("A verified payment and cart items are required");
        }
        double calculatedTotal = calculateTotal(order.getItems());
        if (order.getCouponCode() != null && !order.getCouponCode().isBlank()) {
            calculatedTotal = couponService.discountedTotal(calculatedTotal, order.getCouponCode());
        }
        Order existingOrder = orderRepository.findByPaymentIntentId(order.getPaymentIntentId()).orElse(null);
        if (existingOrder != null) {
            if (!currentUser.getId().equals(existingOrder.getUserId())) {
                throw new IllegalArgumentException("Payment intent has already been used");
            }
            if (Math.round(existingOrder.getTotalAmount() * 100) != Math.round(calculatedTotal * 100)) {
                throw new IllegalArgumentException("Payment intent amount does not match the order");
            }
            return existingOrder;
        }
        boolean demoPayment = order.getPaymentIntentId().startsWith(DemoPaymentService.PAYMENT_ID_PREFIX);
        try {
            if (demoPayment) {
                if (demoPaymentService == null
                        || !demoPaymentService.isPaid(order.getPaymentIntentId(), currentUser.getUsername(), calculatedTotal)) {
                    throw new IllegalArgumentException("Demo payment has not been verified");
                }
            } else if (!stripeService.isPaid(order.getPaymentIntentId(), calculatedTotal)) {
                throw new IllegalArgumentException("Payment has not been verified");
            }
        } catch (Exception exception) {
            throw new IllegalArgumentException("Payment verification failed", exception);
        }
        decrementStockForItems(order.getItems());
        order.setTotalAmount(calculatedTotal);
        order.setStatus("Pending");
        Order savedOrder = saveOrder(order);
        if (demoPayment) {
            demoPaymentService.consume(order.getPaymentIntentId(), currentUser.getUsername());
        }
        return savedOrder;
    }

    public Order updateStatus(Long orderId, String status, LocalDate estimatedDeliveryDate,
            String expectedDeliveryTime, Authentication authentication) {
        Order order = getOrderById(orderId);
        if (order == null || !canAccessOrder(order, authentication)) {
            return null;
        }
        boolean admin = isAdmin(authentication);
        if (!admin && !("CANCELLED".equalsIgnoreCase(status) && "Pending".equalsIgnoreCase(order.getStatus()))) {
            throw new IllegalStateException("Customers can only cancel pending orders");
        }
        order.setStatus(status);
        if (estimatedDeliveryDate != null) {
            order.setEstimatedDeliveryDate(estimatedDeliveryDate);
        }
        if (expectedDeliveryTime != null) {
            order.setExpectedDeliveryTime(expectedDeliveryTime);
        }
        return saveOrder(order);
    }

    private boolean isAdmin(Authentication authentication) {
        return authentication.getAuthorities().stream()
                .map(org.springframework.security.core.GrantedAuthority::getAuthority)
                .anyMatch(authority -> "ROLE_ADMIN".equals(authority) || "ROLE_SUPER_ADMIN".equals(authority));
    }

    private double calculateTotal(List<CheckoutItemRequest> items) {
        double total = 0;
        for (CheckoutItemRequest item : items) {
            if (item.getProductId() == null || item.getQuantity() == null || item.getQuantity() < 1 || item.getQuantity() > 100) {
                throw new IllegalArgumentException("Invalid cart item");
            }
            Long productId = java.util.Objects.requireNonNull(item.getProductId(), "productId must not be null");
            Product product = productRepository.findById(productId).orElseThrow(
                    () -> new IllegalArgumentException("Product not found"));
            if (!product.isPublished()) {
                throw new IllegalArgumentException("Product is not available");
            }
            total += product.getPrice() * item.getQuantity();
        }
        return total;
    }

    private void decrementStockForItems(List<CheckoutItemRequest> items) {
        for (CheckoutItemRequest item : items) {
            Long productId = java.util.Objects.requireNonNull(item.getProductId(), "productId must not be null");
            Product product = productRepository.findById(productId).orElseThrow(
                    () -> new IllegalArgumentException("Product not found"));
            if (product.getStockQuantity() == null) {
                continue;
            }
            int updated = productRepository.decrementStockIfAvailable(productId, item.getQuantity());
            if (updated == 0) {
                throw new IllegalStateException("Insufficient stock for product: " + product.getName());
            }
        }
    }

    @SuppressWarnings("null")
    public Order saveOrder(Order order) {
        boolean isNew = order.getId() == null;
        Order savedOrder = orderRepository.save(order);

        // Record History
        String historyMessage = isNew ? "Order placed successfully!" : "Order status updated to " + order.getStatus();
        orderStatusHistoryRepository.save(new OrderStatusHistory(savedOrder.getId(), savedOrder.getStatus(), historyMessage));

        if (isNew && savedOrder.getCustomerEmail() != null
                && !savedOrder.getPaymentIntentId().startsWith(DemoPaymentService.PAYMENT_ID_PREFIX)) {
            String recipient = savedOrder.getCustomerEmail();
            Long orderId = savedOrder.getId();
            if (TransactionSynchronizationManager.isActualTransactionActive()) {
                TransactionSynchronizationManager.registerSynchronization(new TransactionSynchronization() {
                    @Override
                    public void afterCommit() {
                        emailService.sendOrderConfirmationEmail(recipient, orderId);
                    }
                });
            } else {
                emailService.sendOrderConfirmationEmail(recipient, orderId);
            }
        }
        return savedOrder;
    }
}
