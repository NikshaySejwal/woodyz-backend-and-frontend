package com.example.woodyzbackend.repository;

import com.example.woodyzbackend.entity.SupportTicket;
import org.springframework.data.domain.Page;
import org.springframework.data.domain.Pageable;
import org.springframework.data.repository.PagingAndSortingRepository;
import org.springframework.stereotype.Repository;

@Repository
public interface SupportTicketRepository extends PagingAndSortingRepository<SupportTicket, Long> {
    java.util.List<SupportTicket> findByUserId(Long userId);
    Page<SupportTicket> findByUserId(Long userId, Pageable pageable);
    Page<SupportTicket> findByStatus(String status, Pageable pageable);
}
