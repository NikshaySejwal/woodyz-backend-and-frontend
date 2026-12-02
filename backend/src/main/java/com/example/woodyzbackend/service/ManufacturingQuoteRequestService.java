package com.example.woodyzbackend.service;

import java.util.ArrayList;
import java.util.List;
import java.util.Set;

import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

import com.example.woodyzbackend.dto.ManufacturingQuoteRequestCreateDTO;
import com.example.woodyzbackend.dto.ManufacturingQuoteAdminUpdateDTO;
import com.example.woodyzbackend.entity.ManufacturingQuoteRequest;
import com.example.woodyzbackend.entity.User;
import com.example.woodyzbackend.repository.ManufacturingQuoteRequestRepository;
import com.example.woodyzbackend.repository.UserRepository;

@Service
public class ManufacturingQuoteRequestService {

    private static final List<String> PIPELINE = List.of("NEW", "CONTACTED", "QUALIFIED", "ESTIMATE_SENT");
    private static final Set<String> TERMINAL_STATUSES = Set.of("WON", "LOST");
    private final ManufacturingQuoteRequestRepository repository;
    private final UserRepository userRepository;

    public ManufacturingQuoteRequestService(ManufacturingQuoteRequestRepository repository, UserRepository userRepository) {
        this.repository = repository;
        this.userRepository = userRepository;
    }

    public ManufacturingQuoteRequest create(ManufacturingQuoteRequestCreateDTO request) {
        ManufacturingQuoteRequest quote = new ManufacturingQuoteRequest();
        quote.setName(trim(request.getName()));
        quote.setEmail(trim(request.getEmail()));
        quote.setPhone(trim(request.getPhone()));
        quote.setCompany(trimNullable(request.getCompany()));
        quote.setProductType(trim(request.getProductType()));
        quote.setQuantity(request.getQuantity());
        quote.setRequiredDeliveryDate(request.getRequiredDeliveryDate());
        quote.setMaterialPreference(trimNullable(request.getMaterialPreference()));
        quote.setProcessPreference(trimNullable(request.getProcessPreference()));
        quote.setMessage(trim(request.getMessage()));
        quote.setStatus("NEW");
        return repository.save(quote);
    }

    public List<ManufacturingQuoteRequest> findLatest() {
        return new ArrayList<>(repository.findTop50ByOrderByCreatedAtDesc());
    }

    @Transactional
    public ManufacturingQuoteRequest updateAdmin(Long id, ManufacturingQuoteAdminUpdateDTO update) {
        ManufacturingQuoteRequest quote = repository.findById(id).orElse(null);
        if (quote == null) {
            return null;
        }

        String nextStatus = update.getStatus().trim().toUpperCase(java.util.Locale.ROOT);
        if (!isValidTransition(quote.getStatus(), nextStatus)) {
            throw new IllegalArgumentException("Invalid quote status transition");
        }

        String owner = trimNullable(update.getAssignedOwner());
        if (owner != null) {
            User assignee = userRepository.findByUsername(owner);
            if (assignee == null || !Set.of("ADMIN", "SUPER_ADMIN", "SALES", "MANUFACTURING")
                    .contains(assignee.getRole())) {
                throw new IllegalArgumentException("Assigned owner must be an authorized staff account");
            }
        }

        quote.setStatus(nextStatus);
        quote.setAssignedOwner(owner);
        quote.setNextFollowUpDate(update.getNextFollowUpDate());
        quote.setInternalNotes(trimNullable(update.getInternalNotes()));
        return repository.save(quote);
    }

    private boolean isValidTransition(String current, String next) {
        if (current == null || TERMINAL_STATUSES.contains(current)
                || !PIPELINE.contains(next) && !TERMINAL_STATUSES.contains(next)) {
            return false;
        }
        int currentIndex = PIPELINE.indexOf(current);
        int nextIndex = PIPELINE.indexOf(next);
        return next.equals("LOST") || next.equals("WON") && current.equals("ESTIMATE_SENT")
                || nextIndex == currentIndex || nextIndex == currentIndex + 1;
    }

    private String trim(String value) {
        return value == null ? null : value.trim();
    }

    private String trimNullable(String value) {
        String trimmed = trim(value);
        return trimmed == null || trimmed.isEmpty() ? null : trimmed;
    }
}
