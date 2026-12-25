package com.example.woodyzbackend.service;

import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

import com.example.woodyzbackend.entity.Order;
import com.example.woodyzbackend.entity.OrderStatusHistory;
import com.example.woodyzbackend.entity.StripeWebhookEvent;
import com.example.woodyzbackend.repository.OrderRepository;
import com.example.woodyzbackend.repository.OrderStatusHistoryRepository;
import com.example.woodyzbackend.repository.StripeWebhookEventRepository;
import com.stripe.model.Event;
import com.stripe.model.PaymentIntent;

@Service
public class StripeWebhookService {

    @Autowired
    private StripeWebhookEventRepository eventRepository;

    @Autowired(required = false)
    private OrderRepository orderRepository;

    @Autowired(required = false)
    private OrderStatusHistoryRepository orderStatusHistoryRepository;

    @Transactional
    @SuppressWarnings("null")
    public boolean recordEvent(Event event) {
        if (eventRepository.existsByStripeEventId(event.getId())) {
            return false;
        }

        String paymentIntentId = event.getDataObjectDeserializer().getObject()
                .filter(PaymentIntent.class::isInstance)
                .map(PaymentIntent.class::cast)
                .map(PaymentIntent::getId)
                .orElse(null);

        eventRepository.save(new StripeWebhookEvent(event.getId(), event.getType(), paymentIntentId));

        if (paymentIntentId != null && orderRepository != null) {
            updateOrderForEvent(event.getType(), paymentIntentId);
        }
        return true;
    }

    private void updateOrderForEvent(String eventType, String paymentIntentId) {
        if (!"payment_intent.succeeded".equals(eventType)
                && !"payment_intent.payment_failed".equals(eventType)) {
            return;
        }
        Order order = orderRepository.findByPaymentIntentId(paymentIntentId).orElse(null);
        if (order == null || !"Pending".equalsIgnoreCase(order.getStatus())) {
            return;
        }
        if ("payment_intent.succeeded".equals(eventType)) {
            order.setStatus("Paid");
            orderRepository.save(order);
            if (orderStatusHistoryRepository != null) {
                orderStatusHistoryRepository.save(new OrderStatusHistory(
                        order.getId(), "Paid", "Payment confirmed via Stripe webhook"));
            }
        } else {
            order.setStatus("Payment Failed");
            orderRepository.save(order);
            if (orderStatusHistoryRepository != null) {
                orderStatusHistoryRepository.save(new OrderStatusHistory(
                        order.getId(), "Payment Failed", "Payment failed via Stripe webhook"));
            }
        }
    }
}
