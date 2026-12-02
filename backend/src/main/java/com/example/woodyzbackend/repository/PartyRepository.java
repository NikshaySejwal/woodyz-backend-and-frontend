package com.example.woodyzbackend.repository;

import java.util.List;
import java.util.Optional;

import org.springframework.data.jpa.repository.JpaRepository;

import com.example.woodyzbackend.entity.Party;

public interface PartyRepository extends JpaRepository<Party, Long> {
    List<Party> findAllByOrderByNameAsc();
    List<Party> findByPartyTypeInOrderByNameAsc(List<String> partyTypes);
    Optional<Party> findFirstByNormalizedPhone(String normalizedPhone);
    Optional<Party> findFirstByNormalizedEmail(String normalizedEmail);
}
