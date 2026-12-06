package com.example.woodyzbackend.service;

import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.mockito.Mockito.mock;
import static org.mockito.Mockito.verifyNoInteractions;

import java.math.BigDecimal;
import java.util.List;

import org.junit.jupiter.api.Test;

import com.example.woodyzbackend.dto.ManufacturingCatalogItemDTO;
import com.example.woodyzbackend.repository.ManufacturingCatalogItemRepository;

class ManufacturingCatalogServiceTest {

    @Test
    void rejectsPriceRangeWhenMinimumExceedsMaximum() {
        ManufacturingCatalogItemRepository repository = mock(ManufacturingCatalogItemRepository.class);
        ManufacturingCatalogService service = new ManufacturingCatalogService(repository);
        ManufacturingCatalogItemDTO request = new ManufacturingCatalogItemDTO();
        request.setName("Plaque");
        request.setDescription("Custom plaque");
        request.setMinOrderQuantity(10);
        request.setMaterials(List.of("MDF"));
        request.setBasePriceMin(new BigDecimal("250.00"));
        request.setBasePriceMax(new BigDecimal("100.00"));
        request.setLeadTime("2 weeks");

        assertThrows(IllegalArgumentException.class, () -> service.create(request));
        verifyNoInteractions(repository);
    }
}
