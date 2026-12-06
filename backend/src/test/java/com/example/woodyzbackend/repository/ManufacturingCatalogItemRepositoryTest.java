package com.example.woodyzbackend.repository;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.math.BigDecimal;
import java.util.List;

import org.junit.jupiter.api.Test;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.boot.test.autoconfigure.orm.jpa.DataJpaTest;

import com.example.woodyzbackend.entity.ManufacturingCatalogItem;

@DataJpaTest(properties = {
        "spring.datasource.url=jdbc:h2:mem:manufacturing-catalog;DB_CLOSE_DELAY=-1",
        "spring.jpa.hibernate.ddl-auto=create-drop"
})
class ManufacturingCatalogItemRepositoryTest {

    @Autowired
    private ManufacturingCatalogItemRepository repository;

    @Test
    void publicCatalogQueryExcludesDraftTemplates() {
        repository.saveAll(List.of(item("Published plaque", true), item("Draft trophy", false)));

        assertEquals(List.of("Published plaque"), repository.findAllByPublishedTrueOrderByNameAsc()
                .stream().map(ManufacturingCatalogItem::getName).collect(java.util.stream.Collectors.toList()));
        assertEquals(2, repository.findAllByOrderByNameAsc().size());
    }

    private ManufacturingCatalogItem item(String name, boolean published) {
        ManufacturingCatalogItem item = new ManufacturingCatalogItem();
        item.setName(name);
        item.setDescription("Custom manufacturing template");
        item.setMinOrderQuantity(25);
        item.setMaterials(List.of("MDF"));
        item.setBasePriceMin(new BigDecimal("100.00"));
        item.setBasePriceMax(new BigDecimal("200.00"));
        item.setLeadTime("2-3 weeks");
        item.setPublished(published);
        return item;
    }
}
