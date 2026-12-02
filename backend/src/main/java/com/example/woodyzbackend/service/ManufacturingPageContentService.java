package com.example.woodyzbackend.service;

import java.time.LocalDateTime;
import java.util.List;

import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

import com.example.woodyzbackend.dto.ManufacturingFaqDTO;
import com.example.woodyzbackend.dto.ManufacturingPageContentAdminDTO;
import com.example.woodyzbackend.dto.ManufacturingPageContentDTO;
import com.example.woodyzbackend.dto.ManufacturingPageContentUpdateDTO;
import com.example.woodyzbackend.entity.ManufacturingPageContent;
import com.example.woodyzbackend.repository.ManufacturingPageContentRepository;
import com.fasterxml.jackson.core.JsonProcessingException;
import com.fasterxml.jackson.databind.ObjectMapper;

@Service
public class ManufacturingPageContentService {

    private static final int CONTENT_ID = 1;
    private final ManufacturingPageContentRepository repository;
    private final ObjectMapper objectMapper;

    public ManufacturingPageContentService(ManufacturingPageContentRepository repository, ObjectMapper objectMapper) {
        this.repository = repository;
        this.objectMapper = objectMapper;
    }

    @Transactional(readOnly = true)
    public ManufacturingPageContentDTO getPublicContent() {
        ManufacturingPageContent content = repository.findById(CONTENT_ID).orElse(null);
        return content == null || content.getPublishedJson() == null
                ? defaults()
                : deserialize(content.getPublishedJson());
    }

    @Transactional(readOnly = true)
    public ManufacturingPageContentAdminDTO getAdminContent() {
        ManufacturingPageContent entity = repository.findById(CONTENT_ID).orElse(null);
        ManufacturingPageContentDTO content = entity == null || entity.getDraftJson() == null
                ? defaults()
                : deserialize(entity.getDraftJson());
        return new ManufacturingPageContentAdminDTO(content, entity != null && entity.getPublishedJson() != null,
                entity == null ? null : entity.getUpdatedBy(), entity == null ? null : entity.getUpdatedAt());
    }

    @Transactional
    public ManufacturingPageContentAdminDTO save(ManufacturingPageContentUpdateDTO update, String username) {
        ManufacturingPageContent entity = repository.findById(CONTENT_ID).orElseGet(ManufacturingPageContent::new);
        entity.setId(CONTENT_ID);
        String contentJson = serialize(update.getContent());
        entity.setDraftJson(contentJson);
        if (update.isPublish()) {
            entity.setPublishedJson(contentJson);
        }
        entity.setUpdatedBy(username);
        entity.setUpdatedAt(LocalDateTime.now());
        entity = repository.save(entity);
        return new ManufacturingPageContentAdminDTO(update.getContent(), entity.getPublishedJson() != null,
                entity.getUpdatedBy(), entity.getUpdatedAt());
    }

    private ManufacturingPageContentDTO deserialize(String json) {
        try {
            return objectMapper.readValue(json, ManufacturingPageContentDTO.class);
        } catch (JsonProcessingException exception) {
            throw new IllegalStateException("Stored manufacturing page content is invalid", exception);
        }
    }

    private String serialize(ManufacturingPageContentDTO content) {
        try {
            return objectMapper.writeValueAsString(content);
        } catch (JsonProcessingException exception) {
            throw new IllegalStateException("Manufacturing page content could not be stored", exception);
        }
    }

    private ManufacturingPageContentDTO defaults() {
        ManufacturingPageContentDTO content = new ManufacturingPageContentDTO();
        content.setHeadline("Made to spec. Built to deliver.");
        content.setIntro("From a first prototype to a production run, we turn your drawings and ideas into precise, branded products.");
        content.setCapabilities(List.of("CNC routing", "Laser cutting & engraving", "MDF & acrylic fabrication", "UV printing & branding"));
        content.setCategories(List.of("Awards & plaques", "Signage", "Corporate gifts", "Custom fabrication"));
        content.setGallery(List.of());
        ManufacturingFaqDTO faq = new ManufacturingFaqDTO();
        faq.setQuestion("How do I request a quote?");
        faq.setAnswer("Share your product, quantity, finish, and timing using the quote form.");
        content.setFaqs(List.of(faq));
        content.setContactCta("Tell us what you need");
        return content;
    }
}
