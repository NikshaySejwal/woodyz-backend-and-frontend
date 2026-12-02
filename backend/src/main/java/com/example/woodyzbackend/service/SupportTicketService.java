package com.example.woodyzbackend.service;

import com.example.woodyzbackend.entity.SupportTicket;
import com.example.woodyzbackend.repository.SupportTicketRepository;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.stereotype.Service;
import org.springframework.data.domain.Page;
import org.springframework.data.domain.Pageable;

@Service
public class SupportTicketService {
    @Autowired
    private SupportTicketRepository supportTicketRepository;

    public Iterable<SupportTicket> getAllTickets() {
        return supportTicketRepository.findAll(com.example.woodyzbackend.config.Pagination.request(0, 100)).getContent();
    }

    public Page<SupportTicket> getAllTickets(String status, Pageable pageable) {
        return status == null || status.isBlank()
                ? supportTicketRepository.findAll(pageable)
                : supportTicketRepository.findByStatus(status, pageable);
    }

    public java.util.List<SupportTicket> getTicketsByUserId(Long userId) {
        return supportTicketRepository.findByUserId(userId,
                com.example.woodyzbackend.config.Pagination.request(0, 100)).getContent();
    }

    public Page<SupportTicket> getTicketsByUserId(Long userId, Pageable pageable) {
        return supportTicketRepository.findByUserId(userId, pageable);
    }

    @SuppressWarnings("null")
    public SupportTicket getTicketById(Long id) {
        return supportTicketRepository.findById(id).orElse(null);
    }

    @SuppressWarnings("null")
    public SupportTicket saveTicket(SupportTicket ticket) {
        return supportTicketRepository.save(ticket);
    }
}
