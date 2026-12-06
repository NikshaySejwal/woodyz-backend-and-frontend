package com.example.woodyzbackend.dto;

import javax.validation.constraints.Min;

import com.example.woodyzbackend.entity.Product;

public class ProductAdminDTO {

    private Long id;
    private String name;
    private String description;
    private double price;
    private String category;
    private String imageUrl;
    private Boolean published;

    @Min(0)
    private Integer stockQuantity;

    public static ProductAdminDTO from(Product product) {
        ProductAdminDTO response = new ProductAdminDTO();
        response.id = product.getId();
        response.name = product.getName();
        response.description = product.getDescription();
        response.price = product.getPrice();
        response.category = product.getCategory();
        response.imageUrl = product.getImageUrl();
        response.published = product.getPublished();
        response.stockQuantity = product.getStockQuantity();
        return response;
    }

    public Product toProduct() {
        Product product = new Product();
        product.setId(id);
        product.setName(name);
        product.setDescription(description);
        product.setPrice(price);
        product.setCategory(category);
        product.setImageUrl(imageUrl);
        product.setPublished(published);
        product.setStockQuantity(stockQuantity);
        return product;
    }

    public Long getId() { return id; }
    public void setId(Long id) { this.id = id; }
    public String getName() { return name; }
    public void setName(String name) { this.name = name; }
    public String getDescription() { return description; }
    public void setDescription(String description) { this.description = description; }
    public double getPrice() { return price; }
    public void setPrice(double price) { this.price = price; }
    public String getCategory() { return category; }
    public void setCategory(String category) { this.category = category; }
    public String getImageUrl() { return imageUrl; }
    public void setImageUrl(String imageUrl) { this.imageUrl = imageUrl; }
    public Boolean getPublished() { return published; }
    public void setPublished(Boolean published) { this.published = published; }
    public Integer getStockQuantity() { return stockQuantity; }
    public void setStockQuantity(Integer stockQuantity) { this.stockQuantity = stockQuantity; }
}
