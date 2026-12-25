package com.example.woodyzbackend.repository;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.Set;
import java.util.stream.Collectors;

import org.junit.jupiter.api.Test;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.boot.test.autoconfigure.orm.jpa.DataJpaTest;
import org.springframework.boot.test.autoconfigure.orm.jpa.TestEntityManager;
import org.springframework.data.domain.Page;
import org.springframework.data.domain.PageRequest;
import org.springframework.data.domain.Sort;

import com.example.woodyzbackend.entity.Product;

@DataJpaTest(properties = {
        "spring.datasource.url=jdbc:h2:mem:product-repository;DB_CLOSE_DELAY=-1",
        "spring.jpa.hibernate.ddl-auto=create-drop"
})
class ProductRepositoryTest {

    @Autowired
    private ProductRepository productRepository;

    @Autowired
    private TestEntityManager entityManager;

    @Test
    void publicQueriesIncludePublishedAndLegacyProductsButExcludeDrafts() {
        Product published = product("Published item", "Toys", true);
        Product legacy = product("Legacy item", "Toys", null);
        Product draft = product("Draft item", "Toys", false);
        Product otherCategory = product("Other category", "Puzzles", true);
        productRepository.saveAll(java.util.List.of(published, legacy, draft, otherCategory));

        Set<String> allPublicNames = productRepository.findPublishedProducts().stream()
                .map(Product::getName)
                .collect(Collectors.toSet());
        Set<String> toyNames = productRepository.findPublishedProductsByCategory("Toys").stream()
                .map(Product::getName)
                .collect(Collectors.toSet());

        assertEquals(Set.of("Published item", "Legacy item", "Other category"), allPublicNames);
        assertEquals(Set.of("Published item", "Legacy item"), toyNames);
    }

    @Test
    void pagedPublicSearchReturnsOnlyPublishedMatchesAndTotalCount() {
        productRepository.saveAll(java.util.List.of(
                product("Wooden toy one", "Toys", true),
                product("Wooden toy two", "Toys", true),
                product("Wooden toy draft", "Toys", false),
                product("Puzzle", "Puzzles", true)));

        Page<Product> results = productRepository.findPublishedProductsPage("Toys", "Wooden",
                PageRequest.of(0, 1, Sort.by("id")));

        assertEquals(1, results.getContent().size());
        assertEquals("Wooden toy one", results.getContent().get(0).getName());
        assertEquals(2, results.getTotalElements());
        assertEquals(2, results.getTotalPages());
    }

    @Test
    void decrementStockIfAvailableAllowsOnlyOneLastUnitOrder() {
        Product lastUnit = product("Last unit toy", "Toys", true);
        lastUnit.setStockQuantity(1);
        Product saved = productRepository.saveAndFlush(lastUnit);

        int first = productRepository.decrementStockIfAvailable(saved.getId(), 1);
        int second = productRepository.decrementStockIfAvailable(saved.getId(), 1);
        entityManager.flush();
        entityManager.clear();

        assertEquals(1, first);
        assertEquals(0, second);
        assertEquals(0, productRepository.findById(saved.getId()).orElseThrow().getStockQuantity());
    }

    private Product product(String name, String category, Boolean published) {
        Product product = new Product();
        product.setName(name);
        product.setCategory(category);
        product.setPublished(published);
        return product;
    }
}
