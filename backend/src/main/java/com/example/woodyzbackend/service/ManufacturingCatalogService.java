package com.example.woodyzbackend.service;

import java.util.List;
import java.util.stream.Collectors;

import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

import com.example.woodyzbackend.dto.ManufacturingCatalogItemDTO;
import com.example.woodyzbackend.entity.ManufacturingCatalogItem;
import com.example.woodyzbackend.repository.ManufacturingCatalogItemRepository;

@Service
public class ManufacturingCatalogService {

    private final ManufacturingCatalogItemRepository repository;

    public ManufacturingCatalogService(ManufacturingCatalogItemRepository repository) {
        this.repository = repository;
    }

    @Transactional(readOnly = true)
    public List<ManufacturingCatalogItemDTO> getPublishedItems() {
        return toDtos(repository.findAllByPublishedTrueOrderByNameAsc());
    }

    @Transactional(readOnly = true)
    public List<ManufacturingCatalogItemDTO> getAdminItems() {
        return toDtos(repository.findAllByOrderByNameAsc());
    }

    @Transactional
    public ManufacturingCatalogItemDTO create(ManufacturingCatalogItemDTO request) {
        return toDto(repository.save(apply(new ManufacturingCatalogItem(), request)));
    }

    @Transactional
    public ManufacturingCatalogItemDTO update(Long id, ManufacturingCatalogItemDTO request) {
        ManufacturingCatalogItem item = repository.findById(id).orElse(null);
        if (item == null) {
            return null;
        }
        return toDto(repository.save(apply(item, request)));
    }

    @Transactional
    public boolean delete(Long id) {
        if (!repository.existsById(id)) {
            return false;
        }
        repository.deleteById(id);
        return true;
    }

    private ManufacturingCatalogItem apply(ManufacturingCatalogItem item, ManufacturingCatalogItemDTO request) {
        if (request.getBasePriceMin().compareTo(request.getBasePriceMax()) > 0) {
            throw new IllegalArgumentException("Minimum base price cannot exceed maximum base price");
        }
        item.setName(request.getName());
        item.setDescription(request.getDescription());
        item.setMinOrderQuantity(request.getMinOrderQuantity());
        item.setMaterials(request.getMaterials());
        item.setBasePriceMin(request.getBasePriceMin());
        item.setBasePriceMax(request.getBasePriceMax());
        item.setLeadTime(request.getLeadTime());
        item.setPublished(request.isPublished());
        return item;
    }

    private List<ManufacturingCatalogItemDTO> toDtos(List<ManufacturingCatalogItem> items) {
        return items.stream().map(ManufacturingCatalogService::toDto).collect(Collectors.toList());
    }

    private static ManufacturingCatalogItemDTO toDto(ManufacturingCatalogItem item) {
        ManufacturingCatalogItemDTO response = new ManufacturingCatalogItemDTO();
        response.setId(item.getId());
        response.setName(item.getName());
        response.setDescription(item.getDescription());
        response.setMinOrderQuantity(item.getMinOrderQuantity());
        response.setMaterials(item.getMaterials());
        response.setBasePriceMin(item.getBasePriceMin());
        response.setBasePriceMax(item.getBasePriceMax());
        response.setLeadTime(item.getLeadTime());
        response.setPublished(item.isPublished());
        return response;
    }
}
