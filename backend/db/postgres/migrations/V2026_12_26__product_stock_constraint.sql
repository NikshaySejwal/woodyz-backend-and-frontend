-- Enforce non-negative stock quantity at the database level so concurrent
-- conditional decrements cannot oversell a product.
-- Rollback: ALTER TABLE products DROP CONSTRAINT IF EXISTS chk_products_stock_non_negative;

ALTER TABLE products
    ADD CONSTRAINT chk_products_stock_non_negative
    CHECK (stock_quantity IS NULL OR stock_quantity >= 0);
