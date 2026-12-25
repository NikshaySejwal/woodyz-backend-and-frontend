package com.example.woodyzbackend.repository;

import com.example.woodyzbackend.entity.Product;
import org.springframework.data.jpa.repository.JpaRepository;
import org.springframework.data.jpa.repository.Modifying;
import org.springframework.data.domain.Page;
import org.springframework.data.domain.Pageable;
import org.springframework.data.jpa.repository.Query;
import org.springframework.data.repository.query.Param;
import org.springframework.stereotype.Repository;

import java.util.List;

@Repository
public interface ProductRepository extends JpaRepository<Product, Long> {
    boolean existsByImageUrl(String imageUrl);
    List<Product> findByCategory(String category);

    @Query("SELECT p FROM Product p WHERE p.published = true OR p.published IS NULL")
    List<Product> findPublishedProducts();

    @Query("SELECT p FROM Product p WHERE (p.published = true OR p.published IS NULL) AND p.category = :category")
    List<Product> findPublishedProductsByCategory(@Param("category") String category);

    @Query(value = "SELECT p FROM Product p WHERE (p.published = true OR p.published IS NULL) "
            + "AND (:category IS NULL OR p.category = :category) "
            + "AND (:query IS NULL OR LOWER(p.name) LIKE LOWER(CONCAT('%', :query, '%')) "
            + "OR LOWER(p.description) LIKE LOWER(CONCAT('%', :query, '%')))",
            countQuery = "SELECT COUNT(p) FROM Product p WHERE (p.published = true OR p.published IS NULL) "
                    + "AND (:category IS NULL OR p.category = :category) "
                    + "AND (:query IS NULL OR LOWER(p.name) LIKE LOWER(CONCAT('%', :query, '%')) "
                    + "OR LOWER(p.description) LIKE LOWER(CONCAT('%', :query, '%')))")
    Page<Product> findPublishedProductsPage(@Param("category") String category,
            @Param("query") String query, Pageable pageable);

    @Query("SELECT p FROM Product p WHERE LOWER(COALESCE(p.name, '')) LIKE LOWER(CONCAT('%', :query, '%')) "
            + "OR LOWER(COALESCE(p.description, '')) LIKE LOWER(CONCAT('%', :query, '%')) "
            + "OR LOWER(COALESCE(p.category, '')) LIKE LOWER(CONCAT('%', :query, '%'))")
    Page<Product> searchAdminProducts(@Param("query") String query, Pageable pageable);

    @Query("SELECT DISTINCT p.category FROM Product p WHERE (p.published = true OR p.published IS NULL) "
            + "AND p.category IS NOT NULL AND p.category <> '' ORDER BY p.category")
    List<String> findDistinctCategories();

    @Modifying
    @Query("UPDATE Product p SET p.stockQuantity = p.stockQuantity - :quantity "
            + "WHERE p.id = :productId AND p.stockQuantity IS NOT NULL AND p.stockQuantity >= :quantity")
    int decrementStockIfAvailable(@Param("productId") Long productId, @Param("quantity") int quantity);
}
